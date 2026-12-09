//! WCAG criteria implementation details

use a11y_core::Result;
use crate::types::{WcagCriterion, Principle, ConformanceLevel, WcagVersion, Technique, TestProcedure, CriterionMetadata, TechniqueType, TestStep, TestExpectation, ExpectationOutcome, CriterionMetadata, TestStep, TestExpectation, ExpectationOutcome};

/// Criterion implementations with detailed test procedures
pub mod criterion_impls {
    use super::*;

    /// 1.1.1 Non-text Content
    pub fn criterion_1_1_1() -> WcagCriterion {
        WcagCriterion {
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
                Technique { id: "H24".to_string(), name: "Providing text alternatives for the area elements of image maps".to_string(), description: "Providing text alternatives for the area elements of image maps".to_string(), technique_type: TechniqueType::Sufficient, criteria: vec!["1.1.1".to_string()] },
            ],
            tests: vec![
                TestProcedure {
                    id: "1.1.1-img-alt".to_string(),
                    name: "Images have alt text".to_string(),
                    description: "Check that all img elements have meaningful alt attributes".to_string(),
                    steps: vec![
                        TestStep { description: "Find all img elements".to_string(), action: "querySelectorAll('img')".to_string(), selector: Some("img".to_string()) },
                        TestStep { description: "Check each img has alt attribute".to_string(), action: "verify alt attribute exists".to_string(), selector: Some("img[alt]".to_string()) },
                        TestStep { description: "Verify alt text is meaningful".to_string(), action: "check alt text is not empty and descriptive".to_string(), selector: None },
                    ],
                    expected: TestExpectation { outcome: ExpectationOutcome::Pass, description: "All images have meaningful alt text".to_string() },
                },
                TestProcedure {
                    id: "1.1.1-area-alt".to_string(),
                    name: "Area elements have alt text".to_string(),
                    description: "Check that all area elements in image maps have alt attributes".to_string(),
                    steps: vec![
                        TestStep { description: "Find all area elements".to_string(), action: "querySelectorAll('area')".to_string(), selector: Some("area".to_string()) },
                        TestStep { description: "Check alt attribute".to_string(), action: "verify alt attribute exists and is meaningful".to_string(), selector: Some("area[alt]".to_string()) },
                    ],
                    expected: TestExpectation { outcome: ExpectationOutcome::Pass, description: "All area elements have meaningful alt text".to_string() },
                },
            ],
            metadata: CriterionMetadata { tags: vec!["images".to_string(), "alt-text".to_string(), "non-text".to_string()], related: vec!["1.2.1".to_string(), "1.4.5".to_string()], last_updated: "2023-01-01".to_string(), author: Some("W3C".to_string()) },
        }
    }

    /// 1.3.1 Info and Relationships
    pub fn criterion_1_3_1() -> WcagCriterion {
        WcagCriterion {
            id: "1.3.1".to_string(),
            name: "Info and Relationships".to_string(),
            description: "Information, structure, and relationships conveyed through presentation can be programmatically determined or are available in text.".to_string(),
            principle: Principle::Perceivable,
            guideline: "1.3".to_string(),
            level: ConformanceLevel::A,
            version: WcagVersion::V2_1,
            techniques: vec![
                Technique { id: "H42".to_string(), name: "Using h1-h6 to identify headings".to_string(), description: "Using h1-h6 to identify headings".to_string(), technique_type: TechniqueType::Sufficient, criteria: vec!["1.3.1".to_string()] },
                Technique { id: "H43".to_string(), name: "Using id and headers attributes to associate data cells with header cells".to_string(), description: "Using id and headers attributes to associate data cells with header cells".to_string(), technique_type: TechniqueType::Sufficient, criteria: vec!["1.3.1".to_string()] },
                Technique { id: "H44".to_string(), name: "Using label elements to associate text labels with form controls".to_string(), description: "Using label elements to associate text labels with form controls".to_string(), technique_type: TechniqueType::Sufficient, criteria: vec!["1.3.1".to_string()] },
            ],
            tests: vec![
                TestProcedure {
                    id: "1.3.1-headings".to_string(),
                    name: "Proper heading structure".to_string(),
                    description: "Check that headings use h1-h6 elements and form a logical hierarchy".to_string(),
                    steps: vec![
                        TestStep { description: "Find all heading elements".to_string(), action: "querySelectorAll('h1, h2, h3, h4, h5, h6')".to_string(), selector: Some("h1, h2, h3, h4, h5, h6".to_string()) },
                        TestStep { description: "Check heading hierarchy".to_string(), action: "verify headings don't skip levels".to_string(), selector: None },
                    ],
                    expected: TestExpectation { outcome: ExpectationOutcome::Pass, description: "Headings form a logical hierarchy".to_string() },
                },
                TestProcedure {
                    id: "1.3.1-labels".to_string(),
                    name: "Form labels".to_string(),
                    description: "Check that form controls have associated labels".to_string(),
                    steps: vec![
                        TestStep { description: "Find all input, select, textarea elements".to_string(), action: "querySelectorAll('input, select, textarea')".to_string(), selector: Some("input, select, textarea".to_string()) },
                        TestStep { description: "Check for associated label".to_string(), action: "verify label via for/id or wrapping".to_string(), selector: None },
                    ],
                    expected: TestExpectation { outcome: ExpectationOutcome::Pass, description: "All form controls have associated labels".to_string() },
                },
            ],
            metadata: CriterionMetadata { tags: vec!["headings".to_string(), "labels".to_string(), "tables".to_string()], related: vec!["1.3.2".to_string(), "2.4.6".to_string()], last_updated: "2023-01-01".to_string(), author: Some("W3C".to_string()) },
        }
    }

    /// 1.4.3 Contrast (Minimum)
    pub fn criterion_1_4_3() -> WcagCriterion {
        WcagCriterion {
            id: "1.4.3".to_string(),
            name: "Contrast (Minimum)".to_string(),
            description: "The visual presentation of text and images of text has a contrast ratio of at least 4.5:1.".to_string(),
            principle: Principle::Perceivable,
            guideline: "1.4".to_string(),
            level: ConformanceLevel::AA,
            version: WcagVersion::V2_1,
            techniques: vec![],
            tests: vec![
                TestProcedure {
                    id: "1.4.3-text-contrast".to_string(),
                    name: "Text contrast ratio".to_string(),
                    description: "Check that text has a contrast ratio of at least 4.5:1 against its background".to_string(),
                    steps: vec![
                        TestStep { description: "Find all text elements".to_string(), action: "get all elements with text content".to_string(), selector: None },
                        TestStep { description: "Calculate contrast ratio".to_string(), action: "compute contrast ratio for each text element".to_string(), selector: None },
                        TestStep { description: "Check ratio >= 4.5:1".to_string(), action: "verify contrast ratio meets minimum".to_string(), selector: None },
                    ],
                    expected: TestExpectation { outcome: ExpectationOutcome::Pass, description: "All text has contrast ratio of at least 4.5:1".to_string() },
                },
            ],
            metadata: CriterionMetadata { tags: vec!["contrast".to_string(), "color".to_string(), "text".to_string()], related: vec!["1.4.6".to_string(), "1.4.11".to_string()], last_updated: "2023-01-01".to_string(), author: Some("W3C".to_string()) },
        }
    }

    /// 2.1.1 Keyboard
    pub fn criterion_2_1_1() -> WcagCriterion {
        WcagCriterion {
            id: "2.1.1".to_string(),
            name: "Keyboard".to_string(),
            description: "All functionality of the content is operable through a keyboard interface without requiring specific timings for individual keystrokes.".to_string(),
            principle: Principle::Operable,
            guideline: "2.1".to_string(),
            level: ConformanceLevel::A,
            version: WcagVersion::V2_1,
            techniques: vec![],
            tests: vec![
                TestProcedure {
                    id: "2.1.1-keyboard-access".to_string(),
                    name: "Keyboard accessibility".to_string(),
                    description: "Check that all interactive elements are keyboard accessible".to_string(),
                    steps: vec![
                        TestStep { description: "Find all interactive elements".to_string(), action: "find buttons, links, inputs, etc.".to_string(), selector: None },
                        TestStep { description: "Check tab accessibility".to_string(), action: "verify elements can be reached via Tab".to_string(), selector: None },
                        TestStep { description: "Check keyboard operation".to_string(), action: "verify all actions work with keyboard".to_string(), selector: None },
                    ],
                    expected: TestExpectation { outcome: ExpectationOutcome::Pass, description: "All functionality is keyboard accessible".to_string() },
                },
            ],
            metadata: CriterionMetadata { tags: vec!["keyboard".to_string(), "interactive".to_string()], related: vec!["2.1.2".to_string(), "2.4.3".to_string()], last_updated: "2023-01-01".to_string(), author: Some("W3C".to_string()) },
        }
    }

    /// 2.4.7 Focus Visible
    pub fn criterion_2_4_7() -> WcagCriterion {
        WcagCriterion {
            id: "2.4.7".to_string(),
            name: "Focus Visible".to_string(),
            description: "Any keyboard operable user interface has a mode of operation where the keyboard focus indicator is visible.".to_string(),
            principle: Principle::Operable,
            guideline: "2.4".to_string(),
            level: ConformanceLevel::AA,
            version: WcagVersion::V2_1,
            techniques: vec![],
            tests: vec![
                TestProcedure {
                    id: "2.4.7-focus-indicator".to_string(),
                    name: "Visible focus indicator".to_string(),
                    description: "Check that focus indicator is visible for all focusable elements".to_string(),
                    steps: vec![
                        TestStep { description: "Tab through all focusable elements".to_string(), action: "simulate Tab navigation".to_string(), selector: None },
                        TestStep { description: "Check focus styles".to_string(), action: "verify :focus styles are visible".to_string(), selector: None },
                    ],
                    expected: TestExpectation { outcome: ExpectationOutcome::Pass, description: "Focus indicator is visible for all focusable elements".to_string() },
                },
            ],
            metadata: CriterionMetadata { tags: vec!["focus".to_string(), "visible".to_string()], related: vec!["2.4.3".to_string(), "2.4.11".to_string()], last_updated: "2023-01-01".to_string(), author: Some("W3C".to_string()) },
        }
    }

    /// 3.1.1 Language of Page
    pub fn criterion_3_1_1() -> WcagCriterion {
        WcagCriterion {
            id: "3.1.1".to_string(),
            name: "Language of Page".to_string(),
            description: "The default human language of each Web page can be programmatically determined.".to_string(),
            principle: Principle::Understandable,
            guideline: "3.1".to_string(),
            level: ConformanceLevel::A,
            version: WcagVersion::V2_1,
            techniques: vec![],
            tests: vec![
                TestProcedure {
                    id: "3.1.1-lang-attribute".to_string(),
                    name: "HTML lang attribute".to_string(),
                    description: "Check that the HTML element has a lang attribute".to_string(),
                    steps: vec![
                        TestStep { description: "Check html element lang attribute".to_string(), action: "verify <html lang=\"...\">".to_string(), selector: Some("html[lang]".to_string()) },
                    ],
                    expected: TestExpectation { outcome: ExpectationOutcome::Pass, description: "Page has valid lang attribute".to_string() },
                },
            ],
            metadata: CriterionMetadata { tags: vec!["language".to_string(), "i18n".to_string()], related: vec!["3.1.2".to_string()], last_updated: "2023-01-01".to_string(), author: Some("W3C".to_string()) },
        }
    }

    /// 4.1.2 Name, Role, Value
    pub fn criterion_4_1_2() -> WcagCriterion {
        WcagCriterion {
            id: "4.1.2".to_string(),
            name: "Name, Role, Value".to_string(),
            description: "For all user interface components, the name and role can be programmatically determined; states, properties, and values that can be set by the user can be programmatically set; and notification of changes to these items is available to user agents, including assistive technologies.".to_string(),
            principle: Principle::Robust,
            guideline: "4.1".to_string(),
            level: ConformanceLevel::A,
            version: WcagVersion::V2_1,
            techniques: vec![],
            tests: vec![
                TestProcedure {
                    id: "4.1.2-aria".to_string(),
                    name: "ARIA attributes".to_string(),
                    description: "Check that custom UI components use ARIA attributes correctly".to_string(),
                    steps: vec![
                        TestStep { description: "Find custom UI components".to_string(), action: "find elements with role attribute".to_string(), selector: Some("[role]".to_string()) },
                        TestStep { description: "Check ARIA attributes".to_string(), action: "verify aria-label, aria-describedby, etc.".to_string(), selector: None },
                    ],
                    expected: TestExpectation { outcome: ExpectationOutcome::Pass, description: "Custom components have proper ARIA attributes".to_string() },
                },
            ],
            metadata: CriterionMetadata { tags: vec!["aria".to_string(), "ui-components".to_string()], related: vec!["4.1.1".to_string()], last_updated: "2023-01-01".to_string(), author: Some("W3C".to_string()) },
        }
    }

    /// Get all built-in criteria
    pub fn get_all_criteria() -> Vec<WcagCriterion> {
        vec![
            criterion_1_1_1(),
            criterion_1_3_1(),
            criterion_1_4_3(),
            criterion_2_1_1(),
            criterion_2_4_7(),
            criterion_3_1_1(),
            criterion_4_1_2(),
        ]
    }
}