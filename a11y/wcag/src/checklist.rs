//! WCAG checklist implementation

use std::sync::Arc;
use tokio::sync::RwLock;
use std::collections::HashMap;
use a11y_core::Result;
use crate::types::{WcagCriterion, Principle, ConformanceLevel, WcagVersion, Technique, TestProcedure, CriterionMetadata, TechniqueType};
use crate::config::ChecklistConfig;
use crate::traits::WcagChecker;
use tracing::{info, debug};

/// WCAG checklist implementation
pub struct WcagChecklistImpl {
    config: Arc<RwLock<ChecklistConfig>>,
    criteria: Arc<RwLock<HashMap<String, WcagCriterion>>>,
    running: Arc<RwLock<bool>>,
}

impl WcagChecklistImpl {
    /// Create a new WCAG checklist
    pub fn new() -> Self {
        let mut checklist = Self {
            config: Arc::new(RwLock::new(ChecklistConfig::default())),
            criteria: Arc::new(RwLock::new(HashMap::new())),
            running: Arc::new(RwLock::new(false)),
        };
        
        checklist.load_builtin_criteria();
        checklist
    }

    /// Load built-in WCAG criteria
    fn load_builtin_criteria(&mut self) {
        // WCAG 2.1 Criteria
        self.add_criterion(WcagCriterion {
            id: "1.1.1".to_string(),
            name: "Non-text Content".to_string(),
            description: "All non-text content that is presented to the user has a text alternative that serves the equivalent purpose.".to_string(),
            principle: Principle::Perceivable,
            guideline: "1.1".to_string(),
            level: ConformanceLevel::A,
            version: WcagVersion::V2_1,
            techniques: vec![
                Technique { id: "G94".to_string(), name: "Providing short text alternative".to_string(), description: "Providing a short text alternative that serves the same purpose".to_string(), technique_type: TechniqueType::Sufficient, criteria: vec!["1.1.1".to_string()] },
                Technique { id: "H37".to_string(), name: "Using alt attributes on img elements".to_string(), description: "Using alt attributes on img elements".to_string(), technique_type: TechniqueType::Sufficient, criteria: vec!["1.1.1".to_string()] },
            ],
            tests: vec![
                TestProcedure {
                    id: "1.1.1-test".to_string(),
                    name: "Check images have alt text".to_string(),
                    description: "Verify all img elements have meaningful alt attributes".to_string(),
                    steps: vec![
                        TestStep { description: "Find all img elements".to_string(), action: "querySelectorAll('img')".to_string(), selector: Some("img".to_string()) },
                        TestStep { description: "Check alt attribute".to_string(), action: "check alt attribute exists and is not empty".to_string(), selector: Some("img[alt]".to_string()) },
                    ],
                    expected: TestExpectation { outcome: ExpectationOutcome::Pass, description: "All images have meaningful alt text".to_string() },
                }
            ],
            metadata: CriterionMetadata { tags: vec!["images".to_string(), "alt-text".to_string()], related: vec!["1.1.1".to_string()], last_updated: "2023-01-01".to_string(), author: Some("W3C".to_string()) },
        });

        // 1.2.1 Audio-only and Video-only (Prerecorded)
        self.add_criterion(WcagCriterion {
            id: "1.2.1".to_string(),
            name: "Audio-only and Video-only (Prerecorded)".to_string(),
            description: "For prerecorded audio-only and prerecorded video-only media, the following are true, except when the audio or video is a media alternative for text and is clearly labeled as such.".to_string(),
            principle: Principle::Perceivable,
            guideline: "1.2".to_string(),
            level: ConformanceLevel::A,
            version: WcagVersion::V2_1,
            techniques: vec![],
            tests: vec![],
            metadata: CriterionMetadata { tags: vec!["audio".to_string(), "video".to_string()], related: vec![], last_updated: "2023-01-01".to_string(), author: Some("W3C".to_string()) },
        });

        // 1.3.1 Info and Relationships
        self.add_criterion(WcagCriterion {
            id: "1.3.1".to_string(),
            name: "Info and Relationships".to_string(),
            description: "Information, structure, and relationships conveyed through presentation can be programmatically determined or are available in text.".to_string(),
            principle: Principle::Perceivable,
            guideline: "1.3".to_string(),
            level: ConformanceLevel::A,
            version: WcagVersion::V2_1,
            techniques: vec![],
            tests: vec![],
            metadata: CriterionMetadata { tags: vec!["structure".to_string(), "semantics".to_string()], related: vec![], last_updated: "2023-01-01".to_string(), author: Some("W3C".to_string()) },
        });

        // 1.4.3 Contrast (Minimum)
        self.add_criterion(WcagCriterion {
            id: "1.4.3".to_string(),
            name: "Contrast (Minimum)".to_string(),
            description: "The visual presentation of text and images of text has a contrast ratio of at least 4.5:1.".to_string(),
            principle: Principle::Perceivable,
            guideline: "1.4".to_string(),
            level: ConformanceLevel::AA,
            version: WcagVersion::V2_1,
            techniques: vec![],
            tests: vec![],
            metadata: CriterionMetadata { tags: vec!["contrast".to_string(), "color".to_string()], related: vec!["1.4.6".to_string()], last_updated: "2023-01-01".to_string(), author: Some("W3C".to_string()) },
        });

        // 1.4.6 Contrast (Enhanced)
        self.add_criterion(WcagCriterion {
            id: "1.4.6".to_string(),
            name: "Contrast (Enhanced)".to_string(),
            description: "The visual presentation of text and images of text has a contrast ratio of at least 7:1.".to_string(),
            principle: Principle::Perceivable,
            guideline: "1.4".to_string(),
            level: ConformanceLevel::AAA,
            version: WcagVersion::V2_1,
            techniques: vec![],
            tests: vec![],
            metadata: CriterionMetadata { tags: vec!["contrast".to_string(), "color".to_string()], related: vec!["1.4.3".to_string()], last_updated: "2023-01-01".to_string(), author: Some("W3C".to_string()) },
        });

        // 2.1.1 Keyboard
        self.add_criterion(WcagCriterion {
            id: "2.1.1".to_string(),
            name: "Keyboard".to_string(),
            description: "All functionality of the content is operable through a keyboard interface without requiring specific timings for individual keystrokes.".to_string(),
            principle: Principle::Operable,
            guideline: "2.1".to_string(),
            level: ConformanceLevel::A,
            version: WcagVersion::V2_1,
            techniques: vec![],
            tests: vec![],
            metadata: CriterionMetadata { tags: vec!["keyboard".to_string()], related: vec![], last_updated: "2023-01-01".to_string(), author: Some("W3C".to_string()) },
        });

        // 2.1.2 No Keyboard Trap
        self.add_criterion(WcagCriterion {
            id: "2.1.2".to_string(),
            name: "No Keyboard Trap".to_string(),
            description: "If keyboard focus can be moved to a component of the page using a keyboard interface, then focus can be moved away from that component using only a keyboard interface.".to_string(),
            principle: Principle::Operable,
            guideline: "2.1".to_string(),
            level: ConformanceLevel::A,
            version: WcagVersion::V2_1,
            techniques: vec![],
            tests: vec![],
            metadata: CriterionMetadata { tags: vec!["keyboard".to_string(), "focus".to_string()], related: vec![], last_updated: "2023-01-01".to_string(), author: Some("W3C".to_string()) },
        });

        // 2.4.3 Focus Order
        self.add_criterion(WcagCriterion {
            id: "2.4.3".to_string(),
            name: "Focus Order".to_string(),
            description: "If a Web page can be navigated sequentially and the navigation sequences affect meaning or operation, focusable components receive focus in an order that preserves meaning and operability.".to_string(),
            principle: Principle::Operable,
            guideline: "2.4".to_string(),
            level: ConformanceLevel::A,
            version: WcagVersion::V2_1,
            techniques: vec![],
            tests: vec![],
            metadata: CriterionMetadata { tags: vec!["focus".to_string(), "navigation".to_string()], related: vec![], last_updated: "2023-01-01".to_string(), author: Some("W3C".to_string()) },
        });

        // 2.4.7 Focus Visible
        self.add_criterion(WcagCriterion {
            id: "2.4.7".to_string(),
            name: "Focus Visible".to_string(),
            description: "Any keyboard operable user interface has a mode of operation where the keyboard focus indicator is visible.".to_string(),
            principle: Principle::Operable,
            guideline: "2.4".to_string(),
            level: ConformanceLevel::AA,
            version: WcagVersion::V2_1,
            techniques: vec![],
            tests: vec![],
            metadata: CriterionMetadata { tags: vec!["focus".to_string(), "visible".to_string()], related: vec![], last_updated: "2023-01-01".to_string(), author: Some("W3C".to_string()) },
        });

        // 3.1.1 Language of Page
        self.add_criterion(WcagCriterion {
            id: "3.1.1".to_string(),
            name: "Language of Page".to_string(),
            description: "The default human language of each Web page can be programmatically determined.".to_string(),
            principle: Principle::Understandable,
            guideline: "3.1".to_string(),
            level: ConformanceLevel::A,
            version: WcagVersion::V2_1,
            techniques: vec![],
            tests: vec![],
            metadata: CriterionMetadata { tags: vec!["language".to_string()], related: vec![], last_updated: "2023-01-01".to_string(), author: Some("W3C".to_string()) },
        });

        // 3.2.1 On Focus
        self.add_criterion(WcagCriterion {
            id: "3.2.1".to_string(),
            name: "On Focus".to_string(),
            description: "When any user interface component receives focus, it does not initiate a change of context.".to_string(),
            principle: Principle::Understandable,
            guideline: "3.2".to_string(),
            level: ConformanceLevel::A,
            version: WcagVersion::V2_1,
            techniques: vec![],
            tests: vec![],
            metadata: CriterionMetadata { tags: vec!["focus".to_string(), "context".to_string()], related: vec![], last_updated: "2023-01-01".to_string(), author: Some("W3C".to_string()) },
        });

        // 3.3.1 Error Identification
        self.add_criterion(WcagCriterion {
            id: "3.3.1".to_string(),
            name: "Error Identification".to_string(),
            description: "If an input error is automatically detected, the item that is in error is identified and the error is described to the user in text.".to_string(),
            principle: Principle::Understandable,
            guideline: "3.3".to_string(),
            level: ConformanceLevel::A,
            version: WcagVersion::V2_1,
            techniques: vec![],
            tests: vec![],
            metadata: CriterionMetadata { tags: vec!["forms".to_string(), "errors".to_string()], related: vec![], last_updated: "2023-01-01".to_string(), author: Some("W3C".to_string()) },
        });

        // 4.1.1 Parsing
        self.add_criterion(WcagCriterion {
            id: "4.1.1".to_string(),
            name: "Parsing".to_string(),
            description: "In content implemented using markup languages, elements have complete start and end tags, elements are nested according to their specifications, elements do not contain duplicate attributes, and any IDs are unique.".to_string(),
            principle: Principle::Robust,
            guideline: "4.1".to_string(),
            level: ConformanceLevel::A,
            version: WcagVersion::V2_1,
            techniques: vec![],
            tests: vec![],
            metadata: CriterionMetadata { tags: vec!["markup".to_string(), "validation".to_string()], related: vec![], last_updated: "2023-01-01".to_string(), author: Some("W3C".to_string()) },
        });

        // 4.1.2 Name, Role, Value
        self.add_criterion(WcagCriterion {
            id: "4.1.2".to_string(),
            name: "Name, Role, Value".to_string(),
            description: "For all user interface components, the name and role can be programmatically determined; states, properties, and values that can be set by the user can be programmatically set; and notification of changes to these items is available to user agents, including assistive technologies.".to_string(),
            principle: Principle::Robust,
            guideline: "4.1".to_string(),
            level: ConformanceLevel::A,
            version: WcagVersion::V2_1,
            techniques: vec![],
            tests: vec![],
            metadata: CriterionMetadata { tags: vec!["aria".to_string(), "ui-components".to_string()], related: vec![], last_updated: "2023-01-01".to_string(), author: Some("W3C".to_string()) },
        });

        // WCAG 2.2 additional criteria
        // 2.4.11 Focus Not Obscured (Minimum)
        self.add_criterion(WcagCriterion {
            id: "2.4.11".to_string(),
            name: "Focus Not Obscured (Minimum)".to_string(),
            description: "When a user interface component receives keyboard focus, the component is not entirely hidden due to author-created content.".to_string(),
            principle: Principle::Operable,
            guideline: "2.4".to_string(),
            level: ConformanceLevel::AA,
            version: WcagVersion::V2_2,
            techniques: vec![],
            tests: vec![],
            metadata: CriterionMetadata { tags: vec!["focus".to_string(), "obscured".to_string()], related: vec!["2.4.12".to_string()], last_updated: "2023-10-01".to_string(), author: Some("W3C".to_string()) },
        });

        // 2.4.12 Focus Not Obscured (Enhanced)
        self.add_criterion(WcagCriterion {
            id: "2.4.12".to_string(),
            name: "Focus Not Obscured (Enhanced)".to_string(),
            description: "When a user interface component receives keyboard focus, no part of the component is hidden by author-created content.".to_string(),
            principle: Principle::Operable,
            guideline: "2.4".to_string(),
            level: ConformanceLevel::AAA,
            version: WcagVersion::V2_2,
            techniques: vec![],
            tests: vec![],
            metadata: CriterionMetadata { tags: vec!["focus".to_string(), "obscured".to_string()], related: vec!["2.4.11".to_string()], last_updated: "2023-10-01".to_string(), author: Some("W3C".to_string()) },
        });

        // 2.5.7 Dragging Movements
        self.add_criterion(WcagCriterion {
            id: "2.5.7".to_string(),
            name: "Dragging Movements".to_string(),
            description: "All functionality that uses a dragging movement for operation can be achieved by a single pointer without dragging, unless dragging is essential.".to_string(),
            principle: Principle::Operable,
            guideline: "2.5".to_string(),
            level: ConformanceLevel::AA,
            version: WcagVersion::V2_2,
            techniques: vec![],
            tests: vec![],
            metadata: CriterionMetadata { tags: vec!["dragging".to_string(), "pointer".to_string()], related: vec![], last_updated: "2023-10-01".to_string(), author: Some("W3C".to_string()) },
        });

        // 3.2.6 Consistent Help
        self.add_criterion(WcagCriterion {
            id: "3.2.6".to_string(),
            name: "Consistent Help".to_string(),
            description: "If a Web page contains any of the following help mechanisms, and those mechanisms are repeated on multiple pages within a set of pages, they occur in the same relative order each time they are repeated, unless a change is initiated by the user.".to_string(),
            principle: Principle::Understandable,
            guideline: "3.2".to_string(),
            level: ConformanceLevel::A,
            version: WcagVersion::V2_2,
            techniques: vec![],
            tests: vec![],
            metadata: CriterionMetadata { tags: vec!["help".to_string(), "consistency".to_string()], related: vec![], last_updated: "2023-10-01".to_string(), author: Some("W3C".to_string()) },
        });

        // 3.3.7 Redundant Entry
        self.add_criterion(WcagCriterion {
            id: "3.3.7".to_string(),
            name: "Redundant Entry".to_string(),
            description: "Information previously entered by or provided to the user that is required to be entered again in the same process is either auto-populated or available for the user to select.".to_string(),
            principle: Principle::Understandable,
            guideline: "3.3".to_string(),
            level: ConformanceLevel::A,
            version: WcagVersion::V2_2,
            techniques: vec![],
            tests: vec![],
            metadata: CriterionMetadata { tags: vec!["forms".to_string(), "redundancy".to_string()], related: vec![], last_updated: "2023-10-01".to_string(), author: Some("W3C".to_string()) },
        });
    }

    fn add_criterion(&mut self, criterion: WcagCriterion) {
        self.criteria.blocking_write().insert(criterion.id.clone(), criterion);
    }
}

#[async_trait::async_trait]
impl WcagChecker for WcagChecklistImpl {
    async fn initialize(&self, config: &ChecklistConfig) -> Result<()> {
        *self.config.write().await = config.clone();
        info!("WCAG checklist initialized with {} criteria", self.criteria.read().await.len());
        Ok(())
    }

    async fn start(&self) -> Result<()> {
        *self.running.write().await = true;
        info!("WCAG checklist started");
        Ok(())
    }

    async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;
        info!("WCAG checklist stopped");
        Ok(())
    }

    async fn get_criterion(&self, id: &str) -> Result<Option<WcagCriterion>> {
        Ok(self.criteria.read().await.get(id).cloned())
    }

    async fn get_all_criteria(&self) -> Vec<WcagCriterion> {
        self.criteria.read().await.values().cloned().collect()
    }

    async fn get_criteria_by_principle(&self, principle: Principle) -> Vec<WcagCriterion> {
        self.criteria.read().await
            .values()
            .filter(|c| c.principle == principle)
            .cloned()
            .collect()
    }

    async fn get_criteria_by_level(&self, level: ConformanceLevel) -> Vec<WcagCriterion> {
        self.criteria.read().await
            .values()
            .filter(|c| c.level == level)
            .cloned()
            .collect()
    }

    async fn get_criteria_by_version(&self, version: WcagVersion) -> Vec<WcagCriterion> {
        self.criteria.read().await
            .values()
            .filter(|c| c.version == version)
            .cloned()
            .collect()
    }
}

impl Default for WcagChecklistImpl {
    fn default() -> Self {
        Self::new()
    }
}