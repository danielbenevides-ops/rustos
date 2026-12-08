//! Job control for shell

use std::collections::HashMap;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct Job {
    pub id: usize,
    pub pid: u32,
    pub command: String,
    pub args: Vec<String>,
    pub started: Instant,
    pub status: JobStatus,
}

#[derive(Debug, Clone, PartialEq)]
pub enum JobStatus {
    Running,
    Stopped,
    Done(i32),
    Terminated(i32),
}

pub struct JobControl {
    jobs: Arc<Mutex<HashMap<usize, Job>>>,
    next_job_id: Arc<Mutex<usize>>,
    current_job: Arc<Mutex<Option<usize>>>,
}

impl JobControl {
    pub fn new() -> Self {
        Self {
            jobs: Arc::new(Mutex::new(HashMap::new())),
            next_job_id: Arc::new(Mutex::new(1)),
            current_job: Arc::new(Mutex::new(None)),
        }
    }
    
    pub fn add_job(&self, pid: u32, command: String, args: Vec<String>) -> usize {
        let mut next_id = self.next_job_id.lock().unwrap();
        let job_id = *next_id;
        *next_id += 1;
        
        let job = Job {
            id: job_id,
            pid,
            command,
            args,
            started: Instant::now(),
            status: JobStatus::Running,
        };
        
        self.jobs.lock().unwrap().insert(job_id, job);
        
        let mut current = self.current_job.lock().unwrap();
        *current = Some(job_id);
        
        job_id
    }
    
    pub fn remove_job(&self, job_id: usize) -> Option<Job> {
        self.jobs.lock().unwrap().remove(&job_id)
    }
    
    pub fn get_job(&self, job_id: usize) -> Option<Job> {
        self.jobs.lock().unwrap().get(&job_id).cloned()
    }
    
    pub fn get_current_job(&self) -> Option<Job> {
        let current = self.current_job.lock().unwrap();
        current.and_then(|id| self.jobs.lock().unwrap().get(&id).cloned())
    }
    
    pub fn list_jobs(&self) -> Vec<Job> {
        self.jobs.lock().unwrap().values().cloned().collect()
    }
    
    pub fn update_job_status(&self, job_id: usize, status: JobStatus) {
        if let Some(job) = self.jobs.lock().unwrap().get_mut(&job_id) {
            job.status = status;
        }
    }
    
    pub fn wait_for_job(&self, job_id: usize) -> Option<i32> {
        let job = self.get_job(job_id)?;
        // In a real implementation, we'd wait on the actual process
        // For now, return the status if done
        match job.status {
            JobStatus::Done(code) | JobStatus::Terminated(code) => Some(code),
            _ => None,
        }
    }
    
    pub fn foreground(&self, job_id: usize) -> Option<u32> {
        let job = self.get_job(job_id)?;
        // Send SIGCONT and wait
        // This is a placeholder - real implementation would use nix::sys::signal
        self.update_job_status(job_id, JobStatus::Running);
        Some(job.pid)
    }
    
    pub fn background(&self, job_id: usize) -> Option<u32> {
        let job = self.get_job(job_id)?;
        // Send SIGCONT
        self.update_job_status(job_id, JobStatus::Running);
        Some(job.pid)
    }
    
    pub fn kill_job(&self, job_id: usize, signal: i32) -> bool {
        if let Some(job) = self.get_job(job_id) {
            // Send signal to process group
            // nix::sys::signal::kill(nix::unistd::Pid::from_raw(job.pid as i32), signal.into()).is_ok()
            true
        } else {
            false
        }
    }
    
    pub fn cleanup_done_jobs(&self) {
        let mut jobs = self.jobs.lock().unwrap();
        jobs.retain(|_, job| {
            !matches!(job.status, JobStatus::Done(_) | JobStatus::Terminated(_))
        });
    }
}

impl Default for JobControl {
    fn default() -> Self {
        Self::new()
    }
}