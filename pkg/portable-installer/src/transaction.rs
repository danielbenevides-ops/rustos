//! Transaction management for atomic installs.

use std::collections::HashMap;
use std::path::PathBuf;
use portable_core::{Error, Result, Package, PackageMetadata};
use serde::{Deserialize, Serialize};
use tokio::fs;

/// Transaction state
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TransactionState {
    Pending,
    Preparing,
    Installing,
    Configuring,
    Verifying,
    Committing,
    Committed,
    RollingBack,
    RolledBack,
    Failed,
}

/// Transaction operation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransactionOperation {
    pub operation_type: TransactionOperationType,
    pub package: PackageMetadata,
    pub source_path: PathBuf,
    pub target_path: PathBuf,
    pub backup_path: Option<PathBuf>,
}

/// Transaction operation type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TransactionOperationType {
    Install,
    Upgrade,
    Remove,
    Configure,
}

/// Transaction
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transaction {
    pub id: String,
    pub state: TransactionState,
    pub operations: Vec<TransactionOperation>,
    pub created: chrono::DateTime<chrono::Utc>,
    pub started: Option<chrono::DateTime<chrono::Utc>>,
    pub completed: Option<chrono::DateTime<chrono::Utc>>,
    pub error: Option<String>,
    pub rollback_data: HashMap<String, Vec<u8>>,
}

impl Transaction {
    pub fn new() -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            state: TransactionState::Pending,
            operations: Vec::new(),
            created: chrono::Utc::now(),
            started: None,
            completed: None,
            error: None,
            rollback_data: HashMap::new(),
        }
    }

    pub fn add_operation(&mut self, operation: TransactionOperation) {
        self.operations.push(operation);
    }

    pub fn start(&mut self) {
        self.state = TransactionState::Preparing;
        self.started = Some(chrono::Utc::now());
    }

    pub fn complete(&mut self) {
        self.state = TransactionState::Committed;
        self.completed = Some(chrono::Utc::now());
    }

    pub fn fail(&mut self, error: String) {
        self.state = TransactionState::Failed;
        self.error = Some(error);
        self.completed = Some(chrono::Utc::now());
    }

    pub fn rollback(&mut self) {
        self.state = TransactionState::RollingBack;
    }

    pub fn rolled_back(&mut self) {
        self.state = TransactionState::RolledBack;
        self.completed = Some(chrono::Utc::now());
    }
}

/// Transaction manager
pub struct TransactionManager {
    transactions: HashMap<String, Transaction>,
    transaction_dir: PathBuf,
}

impl TransactionManager {
    pub fn new(transaction_dir: PathBuf) -> Self {
        Self {
            transactions: HashMap::new(),
            transaction_dir,
        }
    }

    /// Begin a new transaction
    pub fn begin(&mut self) -> Transaction {
        let transaction = Transaction::new();
        let id = transaction.id.clone();
        self.transactions.insert(id.clone(), transaction.clone());
        transaction
    }

    /// Get transaction by ID
    pub fn get(&self, id: &str) -> Option<&Transaction> {
        self.transactions.get(id)
    }

    /// Get mutable transaction by ID
    pub fn get_mut(&mut self, id: &str) -> Option<&mut Transaction> {
        self.transactions.get_mut(id)
    }

    /// Commit transaction
    pub async fn commit(&mut self, id: &str) -> Result<()> {
        let transaction = self.transactions.get_mut(id)
            .ok_or_else(|| Error::NotFound(format!("Transaction not found: {}", id)))?;
        
        transaction.state = TransactionState::Committing;
        
        // Execute all operations
        for operation in &transaction.operations {
            self.execute_operation(operation).await?;
        }
        
        transaction.complete();
        self.save_transaction(transaction).await?;
        
        Ok(())
    }

    /// Rollback transaction
    pub async fn rollback(&mut self, id: &str) -> Result<()> {
        let transaction = self.transactions.get_mut(id)
            .ok_or_else(|| Error::NotFound(format!("Transaction not found: {}", id)))?;
        
        transaction.rollback();
        
        // Rollback operations in reverse order
        for operation in transaction.operations.iter().rev() {
            self.rollback_operation(operation, &transaction.rollback_data).await?;
        }
        
        transaction.rolled_back();
        self.save_transaction(transaction).await?;
        
        Ok(())
    }

    async fn execute_operation(&self, operation: &TransactionOperation) -> Result<()> {
        match operation.operation_type {
            TransactionOperationType::Install => {
                // Copy package to target
                fs::create_dir_all(operation.target_path.parent().unwrap()).await?;
                fs::copy(&operation.source_path, &operation.target_path).await?;
            }
            TransactionOperationType::Upgrade => {
                // Backup existing
                if operation.target_path.exists() {
                    let backup = operation.target_path.with_extension("backup");
                    fs::copy(&operation.target_path, &backup).await?;
                }
                // Install new version
                fs::copy(&operation.source_path, &operation.target_path).await?;
            }
            TransactionOperationType::Remove => {
                if operation.target_path.exists() {
                    fs::remove_file(&operation.target_path).await?;
                }
            }
            TransactionOperationType::Configure => {
                // Run configuration
            }
        }
        Ok(())
    }

    async fn rollback_operation(&self, operation: &TransactionOperation, rollback_data: &HashMap<String, Vec<u8>>) -> Result<()> {
        match operation.operation_type {
            TransactionOperationType::Install => {
                // Remove installed file
                if operation.target_path.exists() {
                    fs::remove_file(&operation.target_path).await?;
                }
            }
            TransactionOperationType::Upgrade => {
                // Restore backup
                if let Some(backup_path) = &operation.backup_path {
                    if backup_path.exists() {
                        fs::copy(backup_path, &operation.target_path).await?;
                    }
                }
            }
            TransactionOperationType::Remove => {
                // Restore from rollback data
                if let Some(data) = rollback_data.get(&operation.target_path.to_string_lossy().to_string()) {
                    fs::write(&operation.target_path, data).await?;
                }
            }
            TransactionOperationType::Configure => {
                // Revert configuration
            }
        }
        Ok(())
    }

    async fn save_transaction(&self, transaction: &Transaction) -> Result<()> {
        fs::create_dir_all(&self.transaction_dir).await?;
        let path = self.transaction_dir.join(format!("{}.json", transaction.id));
        let data = serde_json::to_vec_pretty(transaction)?;
        fs::write(path, data).await?;
        Ok(())
    }

    /// Load transaction from disk
    pub async fn load_transaction(&mut self, id: &str) -> Result<Transaction> {
        let path = self.transaction_dir.join(format!("{}.json", id));
        let data = fs::read(path).await?;
        let transaction: Transaction = serde_json::from_slice(&data)?;
        self.transactions.insert(id.to_string(), transaction.clone());
        Ok(transaction)
    }

    /// List all transactions
    pub fn list_transactions(&self) -> Vec<&Transaction> {
        self.transactions.values().collect()
    }

    /// Clean up old transactions
    pub async fn cleanup(&mut self, max_age: chrono::Duration) -> Result<usize> {
        let cutoff = chrono::Utc::now() - max_age;
        let mut removed = 0;
        
        self.transactions.retain(|id, transaction| {
            if transaction.created < cutoff {
                removed += 1;
                false
            } else {
                true
            }
        });
        
        Ok(removed)
    }
}

impl Default for TransactionManager {
    fn default() -> Self {
        Self::new(PathBuf::from("/var/lib/portable/transactions"))
    }
}