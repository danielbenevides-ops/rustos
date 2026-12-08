//! Text analyzer for screen reader

use std::sync::Arc;
use tokio::sync::RwLock;
use std::collections::HashMap;
use a11y_core::Result;
use crate::types::{ProcessedText, TextSegment, TextAttribute, TextDirection};
use crate::traits::TextAnalyzer;
use crate::config::TextProcessingConfig;
use regex::Regex;
use tracing::{debug, trace};

/// Text analyzer implementation
pub struct TextAnalyzerImpl {
    config: Arc<RwLock<TextProcessingConfig>>,
    abbreviations: Arc<RwLock<HashMap<String, String>>>,
    number_regex: Regex,
    date_regex: Regex,
    time_regex: Regex,
    currency_regex: Regex,
    unit_regex: Regex,
    abbreviation_regex: Regex,
}

impl TextAnalyzerImpl {
    /// Create a new text analyzer
    pub fn new() -> Self {
        let abbreviations = Self::default_abbreviations();
        
        Self {
            config: Arc::new(RwLock::new(TextProcessingConfig::default())),
            abbreviations: Arc::new(RwLock::new(abbreviations)),
            number_regex: Regex::new(r"\b\d+(?:[.,]\d+)?\b").unwrap(),
            date_regex: Regex::new(r"\b\d{1,2}[./-]\d{1,2}[./-]\d{2,4}\b").unwrap(),
            time_regex: Regex::new(r"\b\d{1,2}:\d{2}(?::\d{2})?(?:\s*[ap]m)?\b").unwrap(),
            currency_regex: Regex::new(r"[$€£¥]\s*\d+(?:[.,]\d{2})?").unwrap(),
            unit_regex: Regex::new(r"\b\d+(?:[.,]\d+)?\s*(?:km|m|cm|mm|kg|g|lb|oz|°[CF]|%)\b").unwrap(),
            abbreviation_regex: Regex::new(r"\b[A-Z]{2,}\b").unwrap(),
        }
    }

    /// Default abbreviations
    fn default_abbreviations() -> HashMap<String, String> {
        let mut map = HashMap::new();
        map.insert("etc.".to_string(), "et cetera");
        map.insert("e.g.".to_string(), "for example");
        map.insert("i.e.".to_string(), "that is");
        map.insert("vs.".to_string(), "versus");
        map.insert("mr.".to_string(), "mister");
        map.insert("mrs.".to_string(), "missus");
        map.insert("dr.".to_string(), "doctor");
        map.insert("prof.".to_string(), "professor");
        map.insert("sr.".to_string(), "senior");
        map.insert("jr.".to_string(), "junior");
        map.insert("st.".to_string(), "street");
        map.insert("ave.".to_string(), "avenue");
        map.insert("blvd.".to_string(), "boulevard");
        map.insert("rd.".to_string(), "road");
        map.insert("dept.".to_string(), "department");
        map.insert("inc.".to_string(), "incorporated");
        map.insert("corp.".to_string(), "corporation");
        map.insert("ltd.".to_string(), "limited");
        map.insert("co.".to_string(), "company");
        map.insert("approx.".to_string(), "approximately");
        map.insert("min.".to_string(), "minimum");
        map.insert("max.".to_string(), "maximum");
        map.insert("avg.".to_string(), "average");
        map.insert("est.".to_string(), "estimated");
        map.insert("no.".to_string(), "number");
        map.insert("vol.".to_string(), "volume");
        map.insert("chap.".to_string(), "chapter");
        map.insert("sec.".to_string(), "section");
        map.insert("pg.".to_string(), "page");
        map.insert("fig.".to_string(), "figure");
        map.insert("tbl.".to_string(), "table");
        map.insert("ref.".to_string(), "reference");
        map.insert("app.".to_string(), "appendix");
        map.insert("eds.".to_string(), "editors");
        map.insert("ed.".to_string(), "editor");
        map.insert("trans.".to_string(), "translated by");
        map.insert("vol.".to_string(), "volume");
        map.insert("pp.".to_string(), "pages");
        map.insert("p.".to_string(), "page");
        map
    }

    /// Update configuration
    pub async fn update_config(&self, config: TextProcessingConfig) {
        *self.config.write().await = config;
    }

    /// Add custom abbreviation
    pub async fn add_abbreviation(&self, abbr: String, expansion: String) {
        self.abbreviations.write().await.insert(abbr, expansion);
    }

    /// Process text with all enabled features
    async fn process_text(&self, text: &str, language: Option<&str>) -> Result<String> {
        let config = self.config.read().await;
        let mut result = text.to_string();

        if config.normalize {
            result = self.normalize(&result).await?;
        }

        if config.expand_abbreviations {
            result = self.expand_abbreviations(&result, language).await?;
        }

        if config.process_numbers {
            result = self.process_numbers(&result, language).await?;
        }

        if config.process_dates {
            result = self.process_dates(&result, language).await?;
        }

        if config.process_times {
            result = self.process_times(&result, language).await?;
        }

        if config.process_currencies {
            result = self.process_currencies(&result, language).await?;
        }

        if config.process_units {
            result = self.process_units(&result, language).await?;
        }

        // Custom replacements
        for (from, to) in &config.custom_replacements {
            result = result.replace(from, to);
        }

        // Truncate if too long
        if result.len() > config.max_length {
            result.truncate(config.max_length);
            result.push_str("... [truncated]");
        }

        Ok(result)
    }
}

#[async_trait::async_trait]
impl TextAnalyzer for TextAnalyzerImpl {
    async fn analyze(&self, text: &str, language: Option<&str>) -> Result<ProcessedText> {
        let processed = self.process_text(text, language).await?;
        
        // Create segments (simplified - in reality would preserve attributes)
        let segments = vec![TextSegment {
            text: processed.clone(),
            attributes: Vec::new(),
            start_offset: 0,
            end_offset: text.len(),
        }];

        Ok(ProcessedText {
            original: text.to_string(),
            segments,
            language: language.map(|s| s.to_string()),
            direction: TextDirection::Ltr,
        })
    }

    async fn normalize(&self, text: &str) -> Result<String> {
        // Normalize whitespace
        let mut result = text
            .replace('\r', " ")
            .replace('\t', " ")
            .replace('\u{00A0}', " "); // Non-breaking space
        
        // Collapse multiple spaces
        while result.contains("  ") {
            result = result.replace("  ", " ");
        }
        
        // Trim
        result = result.trim().to_string();
        
        Ok(result)
    }

    async fn expand_abbreviations(&self, text: &str, language: Option<&str>) -> Result<String> {
        let abbreviations = self.abbreviations.read().await;
        let mut result = text.to_string();
        
        for (abbr, expansion) in abbreviations.iter() {
            // Case-insensitive replacement with word boundaries
            let pattern = format!(r"\b{}\b", regex::escape(abbr));
            if let Ok(re) = Regex::new(&pattern) {
                result = re.replace_all(&result, expansion.as_str()).to_string();
            }
        }
        
        Ok(result)
    }

    async fn process_numbers(&self, text: &str, language: Option<&str>) -> Result<String> {
        let lang = language.unwrap_or("en");
        let mut result = text.to_string();
        
        for mat in self.number_regex.find_iter(text).collect::<Vec<_>>().into_iter().rev() {
            let num_str = mat.as_str();
            let spoken = self.number_to_words(num_str, lang)?;
            let start = mat.start();
            let end = mat.end();
            result.replace_range(start..end, &spoken);
        }
        
        Ok(result)
    }

    async fn process_dates(&self, text: &str, language: Option<&str>) -> Result<String> {
        let lang = language.unwrap_or("en");
        let mut result = text.to_string();
        
        for mat in self.date_regex.find_iter(text).collect::<Vec<_>>().into_iter().rev() {
            let date_str = mat.as_str();
            let spoken = self.date_to_words(date_str, lang)?;
            let start = mat.start();
            let end = mat.end();
            result.replace_range(start..end, &spoken);
        }
        
        Ok(result)
    }

    async fn process_times(&self, text: &str, language: Option<&str>) -> Result<String> {
        let lang = language.unwrap_or("en");
        let mut result = text.to_string();
        
        for mat in self.time_regex.find_iter(text).collect::<Vec<_>>().into_iter().rev() {
            let time_str = mat.as_str();
            let spoken = self.time_to_words(time_str, lang)?;
            let start = mat.start();
            let end = mat.end();
            result.replace_range(start..end, &spoken);
        }
        
        Ok(result)
    }

    async fn process_currencies(&self, text: &str, language: Option<&str>) -> Result<String> {
        let lang = language.unwrap_or("en");
        let mut result = text.to_string();
        
        for mat in self.currency_regex.find_iter(text).collect::<Vec<_>>().into_iter().rev() {
            let curr_str = mat.as_str();
            let spoken = self.currency_to_words(curr_str, lang)?;
            let start = mat.start();
            let end = mat.end();
            result.replace_range(start..end, &spoken);
        }
        
        Ok(result)
    }

    async fn process_units(&self, text: &str, language: Option<&str>) -> Result<String> {
        let lang = language.unwrap_or("en");
        let mut result = text.to_string();
        
        for mat in self.unit_regex.find_iter(text).collect::<Vec<_>>().into_iter().rev() {
            let unit_str = mat.as_str();
            let spoken = self.unit_to_words(unit_str, lang)?;
            let start = mat.start();
            let end = mat.end();
            result.replace_range(start..end, &spoken);
        }
        
        Ok(result)
    }
}

impl TextAnalyzerImpl {
    fn number_to_words(&self, num: &str, lang: &str) -> Result<String> {
        // Simplified number to words conversion
        let num = num.replace(',', "");
        if let Ok(n) = num.parse::<f64>() {
            Ok(self.number_to_words_f64(n, lang))
        } else {
            Ok(num)
        }
    }

    fn number_to_words_f64(&self, n: f64, lang: &str) -> String {
        match lang {
            "en" => self.number_to_words_en(n),
            _ => n.to_string(),
        }
    }

    fn number_to_words_en(&self, n: f64) -> String {
        if n.fract() == 0.0 {
            self.integer_to_words_en(n as i64)
        } else {
            format!("{} point {}", 
                self.integer_to_words_en(n.trunc() as i64),
                n.fract().to_string()[2..].chars().map(|c| self.digit_to_word(c)).collect::<Vec<_>>().join(" ")
            )
        }
    }

    fn integer_to_words_en(&self, n: i64) -> String {
        if n == 0 { return "zero".to_string(); }
        if n < 0 { return format!("minus {}", self.integer_to_words_en(-n)); }
        
        let units = ["", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"];
        let teens = ["ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"];
        let tens = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
        
        if n < 10 {
            units[n as usize].to_string()
        } else if n < 20 {
            teens[(n - 10) as usize].to_string()
        } else if n < 100 {
            let ten = tens[(n / 10) as usize];
            let unit = units[(n % 10) as usize];
            if unit.is_empty() { ten } else { format!("{}-{}", ten, unit) }
        } else if n < 1000 {
            let hundred = self.integer_to_words_en(n / 100);
            let rest = n % 100;
            if rest == 0 {
                format!("{} hundred", hundred)
            } else {
                format!("{} hundred and {}", hundred, self.integer_to_words_en(rest))
            }
        } else if n < 1_000_000 {
            let thousand = self.integer_to_words_en(n / 1000);
            let rest = n % 1000;
            if rest == 0 {
                format!("{} thousand", thousand)
            } else {
                format!("{} thousand {}", thousand, self.integer_to_words_en(rest))
            }
        } else if n < 1_000_000_000 {
            let million = self.integer_to_words_en(n / 1_000_000);
            let rest = n % 1_000_000;
            if rest == 0 {
                format!("{} million", million)
            } else {
                format!("{} million {}", million, self.integer_to_words_en(rest))
            }
        } else {
            n.to_string()
        }
    }

    fn digit_to_word(&self, c: char) -> &'static str {
        match c {
            '0' => "zero", '1' => "one", '2' => "two", '3' => "three", '4' => "four",
            '5' => "five", '6' => "six", '7' => "seven", '8' => "eight", '9' => "nine",
            _ => "",
        }
    }

    fn date_to_words(&self, date: &str, lang: &str) -> Result<String> {
        // Simplified date parsing
        let parts: Vec<&str> = date.split(&['/', '-', '.'][..]).collect();
        if parts.len() == 3 {
            let (day, month, year) = (parts[0], parts[1], parts[2]);
            let month_name = self.month_name(month.parse().unwrap_or(1), lang);
            Ok(format!("{} {} {}", day, month_name, year))
        } else {
            Ok(date.to_string())
        }
    }

    fn month_name(&self, month: u32, lang: &str) -> &'static str {
        match lang {
            "en" => match month {
                1 => "January", 2 => "February", 3 => "March", 4 => "April",
                5 => "May", 6 => "June", 7 => "July", 8 => "August",
                9 => "September", 10 => "October", 11 => "November", 12 => "December",
                _ => "Unknown",
            },
            _ => "Unknown",
        }
    }

    fn time_to_words(&self, time: &str, lang: &str) -> Result<String> {
        // Simplified time parsing
        let time = time.to_lowercase();
        if time.contains("am") || time.contains("pm") {
            Ok(time.replace("am", " A M").replace("pm", " P M"))
        } else {
            Ok(time.replace(':', " "))
        }
    }

    fn currency_to_words(&self, curr: &str, lang: &str) -> Result<String> {
        // Simplified currency parsing
        let curr = curr.trim();
        let (symbol, amount) = if curr.starts_with('$') {
            ("dollars", &curr[1..])
        } else if curr.starts_with('€') {
            ("euros", &curr[1..])
        } else if curr.starts_with('£') {
            ("pounds", &curr[1..])
        } else if curr.starts_with('¥') {
            ("yen", &curr[1..])
        } else {
            ("", curr)
        };
        
        let amount = amount.trim().replace(',', "");
        if let Ok(n) = amount.parse::<f64>() {
            let words = self.number_to_words_f64(n, lang);
            if symbol.is_empty() {
                Ok(words)
            } else {
                Ok(format!("{} {}", words, symbol))
            }
        } else {
            Ok(curr.to_string())
        }
    }

    fn unit_to_words(&self, unit: &str, lang: &str) -> Result<String> {
        // Simplified unit parsing
        let unit = unit.trim();
        let parts: Vec<&str> = unit.split_whitespace().collect();
        if parts.len() == 2 {
            let num = parts[0].replace(',', "");
            let unit_name = parts[1];
            if let Ok(n) = num.parse::<f64>() {
                let words = self.number_to_words_f64(n, lang);
                let unit_spoken = match unit_name {
                    "km" => "kilometers",
                    "m" => "meters",
                    "cm" => "centimeters",
                    "mm" => "millimeters",
                    "kg" => "kilograms",
                    "g" => "grams",
                    "lb" => "pounds",
                    "oz" => "ounces",
                    "°C" => "degrees Celsius",
                    "°F" => "degrees Fahrenheit",
                    "%" => "percent",
                    _ => unit_name,
                };
                Ok(format!("{} {}", words, unit_spoken))
            } else {
                Ok(unit.to_string())
            }
        } else {
            Ok(unit.to_string())
        }
    }
}

impl Default for TextAnalyzerImpl {
    fn default() -> Self {
        Self::new()
    }
}