use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkResult {
    pub name: String,
    pub profile: String,
    pub category: String,
    pub iterations: usize,
    pub unit: String,
    pub values: Vec<f64>,
    pub mean: f64,
    pub median: f64,
    pub min: f64,
    pub max: f64,
    pub std_dev: f64,
    pub variance: f64,
    pub timestamp: String,
}

impl BenchmarkResult {
    pub fn new(
        name: impl Into<String>,
        profile: impl Into<String>,
        category: impl Into<String>,
        values: Vec<f64>,
        unit: impl Into<String>,
    ) -> Self {
        let mut sorted = values.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());

        let n = values.len() as f64;
        let sum: f64 = values.iter().sum();
        let mean = sum / n;

        let median = if sorted.len() % 2 == 0 {
            let mid = sorted.len() / 2;
            (sorted[mid - 1] + sorted[mid]) / 2.0
        } else {
            sorted[sorted.len() / 2]
        };

        let min = *sorted.first().unwrap_or(&0.0);
        let max = *sorted.last().unwrap_or(&0.0);

        let variance = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n;
        let std_dev = variance.sqrt();

        Self {
            name: name.into(),
            profile: profile.into(),
            category: category.into(),
            iterations: values.len(),
            unit: unit.into(),
            values,
            mean,
            median,
            min,
            max,
            std_dev,
            variance,
            timestamp: chrono::Utc::now().to_rfc3339(),
        }
    }

    pub fn print(&self) {
        println!("\n=== {} ({}) ===", self.name, self.profile);
        println!("Category: {}", self.category);
        println!("Iterations: {}", self.iterations);
        println!("Unit: {}", self.unit);
        println!("Mean:   {:.2} {}", self.mean, self.unit);
        println!("Median: {:.2} {}", self.median, self.unit);
        println!("Min:    {:.2} {}", self.min, self.unit);
        println!("Max:    {:.2} {}", self.max, self.unit);
        println!("StdDev: {:.2} {}", self.std_dev, self.unit);
        println!("Variance: {:.2}", self.variance);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkSuite {
    pub results: Vec<BenchmarkResult>,
    pub summary: SuiteSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SuiteSummary {
    pub total_benchmarks: usize,
    pub total_iterations: usize,
    pub profiles_tested: Vec<String>,
    pub categories_tested: Vec<String>,
    pub timestamp: String,
}

impl BenchmarkSuite {
    pub fn new() -> Self {
        Self {
            results: Vec::new(),
            summary: SuiteSummary {
                total_benchmarks: 0,
                total_iterations: 0,
                profiles_tested: Vec::new(),
                categories_tested: Vec::new(),
                timestamp: chrono::Utc::now().to_rfc3339(),
            },
        }
    }

    pub fn add_result(&mut self, result: BenchmarkResult) {
        self.results.push(result);
        self.update_summary();
    }

    fn update_summary(&mut self) {
        self.summary.total_benchmarks = self.results.len();
        self.summary.total_iterations = self.results.iter().map(|r| r.iterations).sum();
        self.summary.profiles_tested = self
            .results
            .iter()
            .map(|r| r.profile.clone())
            .collect::<std::collections::HashSet<_>>()
            .into_iter()
            .collect();
        self.summary.categories_tested = self
            .results
            .iter()
            .map(|r| r.category.clone())
            .collect::<std::collections::HashSet<_>>()
            .into_iter()
            .collect();
    }

    pub fn get_results_by_category(&self, category: &str) -> Vec<&BenchmarkResult> {
        self.results.iter().filter(|r| r.category == category).collect()
    }

    pub fn get_results_by_profile(&self, profile: &str) -> Vec<&BenchmarkResult> {
        self.results.iter().filter(|r| r.profile == profile).collect()
    }
}