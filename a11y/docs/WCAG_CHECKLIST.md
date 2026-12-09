# WCAG 2.1/2.2 Compliance Checklist

This document outlines the WCAG guidelines supported by the RustOS accessibility subsystem and how to verify compliance.

## Level A (Minimum)

### 1. Perceivable

#### 1.1.1 Non-text Content (A)
- **Requirement**: All non-text content has a text alternative
- **Test**: Check images have `alt` text, form controls have labels, icons have accessible names
- **Tools**: `accerciser`, `at-spi-inspector`
- **Automation**: Partial (can detect missing alt text)

#### 1.2.1 Audio-only and Video-only (Prerecorded) (A)
- **Requirement**: Provide alternatives for prerecorded audio/video
- **Test**: Verify transcripts for audio, captions for video
- **Tools**: Manual review
- **Automation**: Not automated

#### 1.3.1 Info and Relationships (A)
- **Requirement**: Information and relationships conveyed through presentation are programmatically determinable
- **Test**: Heading structure, table headers, form labels, list markup
- **Tools**: `accerciser`, screen reader testing
- **Automation**: Partial

#### 1.3.2 Meaningful Sequence (A)
- **Requirement**: Correct reading sequence
- **Test**: Tab order, DOM order matches visual order
- **Tools**: Keyboard navigation test
- **Automation**: Partial

#### 1.3.3 Sensory Characteristics (A)
- **Requirement**: Instructions don't rely solely on sensory characteristics
- **Test**: No "click the red button" without additional identification
- **Tools**: Manual review
- **Automation**: Not automated

#### 1.4.1 Use of Color (A)
- **Requirement**: Color is not the only visual means of conveying information
- **Test**: Error states, links, required fields have non-color indicators
- **Tools**: High contrast mode test, color blindness simulator
- **Automation**: Partial

#### 1.4.2 Audio Control (A)
- **Requirement**: Audio that plays automatically can be paused/stopped
- **Test**: Check for auto-playing audio controls
- **Tools**: Manual test
- **Automation**: Not automated

### 2. Operable

#### 2.1.1 Keyboard (A)
- **Requirement**: All functionality operable through keyboard
- **Test**: Tab through all interactive elements, verify no keyboard traps
- **Tools**: Keyboard-only navigation test
- **Automation**: Partial

#### 2.1.2 No Keyboard Trap (A)
- **Requirement**: Keyboard focus can be moved away from any component
- **Test**: Tab into and out of all components
- **Tools**: Keyboard test
- **Automation**: Partial

#### 2.2.1 Timing Adjustable (A)
- **Requirement**: Time limits can be extended/turned off
- **Test**: Check for session timeouts, auto-advancing carousels
- **Tools**: Manual review
- **Automation**: Not automated

#### 2.2.2 Pause, Stop, Hide (A)
- **Requirement**: Moving/blinking content can be paused
- **Test**: Carousels, animations, live regions have controls
- **Tools**: Manual test
- **Automation**: Partial

#### 2.3.1 Three Flashes or Below Threshold (A)
- **Requirement**: No content flashes more than 3 times per second
- **Test**: Check animations, videos
- **Tools**: Manual review
- **Automation**: Not automated

#### 2.4.1 Bypass Blocks (A)
- **Requirement**: Mechanism to bypass repeated content
- **Test**: Skip links, landmarks, headings
- **Tools**: Screen reader test
- **Automation**: Partial

#### 2.4.2 Page Titled (A)
- **Requirement**: Pages have descriptive titles
- **Test**: Check `<title>` element
- **Tools**: Automated
- **Automation**: Yes

#### 2.4.3 Focus Order (A)
- **Requirement**: Focus order preserves meaning
- **Test**: Tab through page, verify logical order
- **Tools**: Keyboard test
- **Automation**: Partial

#### 2.4.4 Link Purpose (In Context) (A)
- **Requirement**: Link purpose clear from link text or context
- **Test**: No "click here" links without context
- **Tools**: Screen reader test, `accerciser`
- **Automation**: Partial

### 3. Understandable

#### 3.1.1 Language of Page (A)
- **Requirement**: Default language programmatically determinable
- **Test**: Check `lang` attribute on `<html>`
- **Tools**: Automated
- **Automation**: Yes

#### 3.2.1 On Focus (A)
- **Requirement**: No change of context on focus
- **Test**: Focus doesn't trigger navigation, popups, form submission
- **Tools**: Keyboard test
- **Automation**: Partial

#### 3.2.2 On Input (A)
- **Requirement**: Changing component setting doesn't change context
- **Test**: Checkboxes, radio buttons don't auto-submit
- **Tools**: Manual test
- **Automation**: Partial

#### 3.3.1 Error Identification (A)
- **Requirement**: Errors identified and described in text
- **Test**: Form validation messages are accessible
- **Tools**: Screen reader test
- **Automation**: Partial

#### 3.3.2 Labels or Instructions (A)
- **Requirement**: Labels/instructions provided for user input
- **Test**: All form fields have associated labels
- **Tools**: `accerciser`, `at-spi-inspector`
- **Automation**: Yes

#### 4.1.1 Parsing (A)
- **Requirement**: Markup is well-formed
- **Test**: HTML validation
- **Tools**: HTML validator
- **Automation**: Yes

#### 4.1.2 Name, Role, Value (A)
- **Requirement**: UI components have accessible name, role, value
- **Test**: Check AT-SPI/ARIA attributes
- **Tools**: `accerciser`, `at-spi-inspector`
- **Automation**: Yes

## Level AA (Standard)

### 1. Perceivable

#### 1.2.4 Captions (Live) (AA)
- **Requirement**: Live audio has captions
- **Test**: Live streams, meetings have captioning
- **Tools**: Manual review
- **Automation**: Not automated

#### 1.2.5 Audio Description (Prerecorded) (AA)
- **Requirement**: Prerecorded video has audio description
- **Test**: Video content has audio description track
- **Tools**: Manual review
- **Automation**: Not automated

#### 1.3.4 Orientation (AA)
- **Requirement**: Content not restricted to single orientation
- **Test**: Works in portrait and landscape
- **Tools**: Resize window test
- **Automation**: Partial

#### 1.3.5 Identify Input Purpose (AA)
- **Requirement**: Input purpose programmatically determinable
- **Test**: `autocomplete` attributes on form fields
- **Tools**: Automated
- **Automation**: Yes

#### 1.4.3 Contrast (Minimum) (AA)
- **Requirement**: Text contrast ratio ≥ 4.5:1 (3:1 for large text)
- **Test**: Measure all text/background combinations
- **Tools**: Color contrast analyzer, high contrast mode
- **Automation**: Yes

#### 1.4.4 Resize Text (AA)
- **Requirement**: Text resizable to 200% without loss
- **Test**: Browser zoom to 200%, check for clipping/overlap
- **Tools**: Browser zoom test
- **Automation**: Partial

#### 1.4.5 Images of Text (AA)
- **Requirement**: Text used instead of images of text
- **Test**: No text in images (logos excepted)
- **Tools**: Manual review
- **Automation**: Not automated

#### 1.4.10 Reflow (AA)
- **Requirement**: Content reflows without horizontal scrolling at 320px
- **Test**: Resize viewport to 320px width
- **Tools**: Responsive design test
- **Automation**: Partial

#### 1.4.11 Non-text Contrast (AA)
- **Requirement**: UI components and graphics have 3:1 contrast
- **Test**: Buttons, icons, form borders, focus indicators
- **Tools**: Color contrast analyzer
- **Automation**: Partial

#### 1.4.12 Text Spacing (AA)
- **Requirement**: No loss of content with custom text spacing
- **Test**: Line height 1.5x, paragraph spacing 2x, letter spacing 0.12x, word spacing 0.16x
- **Tools**: Text spacing bookmarklet
- **Automation**: Partial

#### 1.4.13 Content on Hover or Focus (AA)
- **Requirement**: Hover/focus content is dismissible, hoverable, persistent
- **Test**: Tooltips, menus, popovers
- **Tools**: Keyboard and mouse test
- **Automation**: Partial

### 2. Operable

#### 2.4.5 Multiple Ways (AA)
- **Requirement**: Multiple ways to find pages
- **Test**: Navigation, search, site map, table of contents
- **Tools**: Manual review
- **Automation**: Not automated

#### 2.4.6 Headings and Labels (AA)
- **Requirement**: Headings and labels describe topic/purpose
- **Test**: Descriptive headings, form labels
- **Tools**: Screen reader test
- **Automation**: Partial

#### 2.4.7 Focus Visible (AA)
- **Requirement**: Keyboard focus indicator visible
- **Test**: Tab through page, verify focus styles
- **Tools**: Keyboard test, high contrast mode
- **Automation**: Yes

### 3. Understandable

#### 3.1.2 Language of Parts (AA)
- **Requirement**: Language of parts programmatically determinable
- **Test**: `lang` attributes on foreign language content
- **Tools**: Automated
- **Automation**: Yes

#### 3.2.3 Consistent Navigation (AA)
- **Requirement**: Navigation mechanisms consistent across pages
- **Test**: Header, footer, sidebar navigation same on all pages
- **Tools**: Manual review
- **Automation**: Not automated

#### 3.2.4 Consistent Identification (AA)
- **Requirement**: Components with same function identified consistently
- **Test**: Same icon/label for same function
- **Tools**: Manual review
- **Automation**: Not automated

#### 3.3.3 Error Suggestion (AA)
- **Requirement**: Error suggestions provided
- **Test**: Form errors suggest correction
- **Tools**: Form validation test
- **Automation**: Partial

#### 3.3.4 Error Prevention (Legal, Financial, Data) (AA)
- **Requirement**: Reversible, checked, or confirmed for critical actions
- **Test**: Confirmation dialogs, review steps for critical forms
- **Tools**: Manual test
- **Automation**: Not automated

## Level AAA (Enhanced)

### 1. Perceivable

#### 1.2.6 Sign Language (Prerecorded) (AAA)
- **Requirement**: Sign language for prerecorded audio
- **Test**: Video has sign language interpretation
- **Tools**: Manual review
- **Automation**: Not automated

#### 1.2.7 Extended Audio Description (Prerecorded) (AAA)
- **Requirement**: Extended audio description for prerecorded video
- **Test**: Video pauses for audio description
- **Tools**: Manual review
- **Automation**: Not automated

#### 1.2.8 Media Alternative (Prerecorded) (AAA)
- **Requirement**: Text alternative for prerecorded media
- **Test**: Full text transcript available
- **Tools**: Manual review
- **Automation**: Not automated

#### 1.2.9 Audio-only (Live) (AAA)
- **Requirement**: Live audio has text alternative
- **Test**: Live streams have real-time captions/transcript
- **Tools**: Manual review
- **Automation**: Not automated

#### 1.4.6 Contrast (Enhanced) (AAA)
- **Requirement**: Text contrast ratio ≥ 7:1 (4.5:1 for large text)
- **Test**: Measure all text combinations
- **Tools**: Color contrast analyzer
- **Automation**: Yes

#### 1.4.7 Low or No Background Audio (AAA)
- **Requirement**: Audio foreground 20dB louder than background
- **Test**: Audio quality review
- **Tools**: Audio analysis
- **Automation**: Not automated

#### 1.4.8 Visual Presentation (AAA)
- **Requirement**: Text blocks have specific formatting options
- **Test**: Line width ≤ 80 chars, justified text not used, line spacing, colors customizable
- **Tools**: Manual review
- **Automation**: Partial

#### 1.4.9 Images of Text (No Exception) (AAA)
- **Requirement**: No images of text (including logos)
- **Test**: All text is real text
- **Tools**: Manual review
- **Automation**: Not automated

### 2. Operable

#### 2.1.3 Keyboard (No Exception) (AAA)
- **Requirement**: All functionality keyboard operable without exception
- **Test**: No mouse-only interactions
- **Tools**: Keyboard-only test
- **Automation**: Partial

#### 2.2.3 No Timing (AAA)
- **Requirement**: No time limits
- **Test**: No session timeouts, no timed content
- **Tools**: Manual review
- **Automation**: Not automated

#### 2.2.4 Interruptions (AAA)
- **Requirement**: Interruptions can be postponed/suppressed
- **Test**: Alerts, notifications can be delayed
- **Tools**: Manual test
- **Automation**: Not automated

#### 2.2.5 Re-authenticating (AAA)
- **Requirement**: Re-authentication doesn't lose data
- **Test**: Session expiry preserves form data
- **Tools**: Manual test
- **Automation**: Not automated

#### 2.3.2 Three Flashes (AAA)
- **Requirement**: No content flashes more than 3 times per second
- **Test**: Strict flash threshold
- **Tools**: Flash analyzer
- **Automation**: Partial

#### 2.4.8 Location (AAA)
- **Requirement**: User's location within site available
- **Test**: Breadcrumbs, current page indicator
- **Tools**: Manual review
- **Automation**: Not automated

#### 2.4.9 Link Purpose (Link Only) (AAA)
- **Requirement**: Link purpose clear from link text alone
- **Test**: No ambiguous links
- **Tools**: Screen reader test
- **Automation**: Partial

#### 2.4.10 Section Headings (AAA)
- **Requirement**: Section headings organize content
- **Test**: Proper heading hierarchy
- **Tools**: Heading structure test
- **Automation**: Yes

### 3. Understandable

#### 3.1.3 Unusual Words (AAA)
- **Requirement**: Mechanism for unusual words
- **Test**: Glossary, definitions, tooltips for jargon
- **Tools**: Manual review
- **Automation**: Not automated

#### 3.1.4 Abbreviations (AAA)
- **Requirement**: Mechanism for abbreviations
- **Test**: `<abbr>` tags, definitions on first use
- **Tools**: Automated
- **Automation**: Partial

#### 3.1.5 Reading Level (AAA)
- **Requirement**: Reading level ≤ lower secondary education
- **Test**: Readability analysis
- **Tools**: Readability analyzer
- **Automation**: Partial

#### 3.1.6 Pronunciation (AAA)
- **Requirement**: Mechanism for pronunciation
- **Test**: Ruby annotations, phonetic guides
- **Tools**: Manual review
- **Automation**: Not automated

#### 3.2.5 Change on Request (AAA)
- **Requirement**: Context changes only on request
- **Test**: No auto-redirects, auto-refresh
- **Tools**: Manual test
- **Automation**: Partial

### 4. Robust

#### 4.1.3 Status Messages (AA)
- **Requirement**: Status messages programmatically determinable
- **Test**: Live regions for status updates
- **Tools**: Screen reader test, `accerciser`
- **Automation**: Partial

## RustOS-Specific Checks

### Screen Reader Compatibility
- [ ] Orca starts and reads desktop
- [ ] Focus announcements work
- [ ] Caret tracking works
- [ ] Say-all functions
- [ ] Braille output synchronized

### Magnifier Compatibility
- [ ] All zoom levels functional
- [ ] Follow modes work
- [ ] Color enhancements work
- [ ] No visual artifacts

### High Contrast
- [ ] All themes apply correctly
- [ ] GTK/Qt/Wayland all themed
- [ ] Custom colors work
- [ ] No invisible elements

### Keyboard Navigation
- [ ] All functions keyboard accessible
- [ ] Sticky/slow/bounce keys work
- [ ] On-screen keyboard functional
- [ ] Focus visible in all states

### Voice Control
- [ ] Wake word detection
- [ ] Command recognition
- [ ] Dictation accuracy
- [ ] Push-to-talk works

### Braille
- [ ] Device auto-detected
- [ ] Text renders correctly
- [ ] Navigation commands work
- [ ] Cursor tracking works

### Sign Language
- [ ] Avatar loads
- [ ] Translation accuracy
- [ ] Speed control
- [ ] Replay works

## Running Compliance Checks

```bash
# Run all WCAG checks
a11y-daemon test wcag

# Check specific guideline
a11y-daemon test wcag --guideline 1.4.3

# Generate report
a11y-daemon test report --format html > report.html

# Run accessibility test suite
a11y-daemon test run --suite wcag
```

## Exemptions

Document any exemptions with:
- Guideline ID
- Reason for exemption
- Expiration date
- Approved by

```toml
[[wcag.exemptions]]
guideline_id = "1.2.5"
reason = "Legacy video content without audio description"
expires = "2025-12-31"
approved_by = "Accessibility Team"
```