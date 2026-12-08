//! Common types for accessibility subsystem

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;

/// Accessibility role types (aligned with AT-SPI/WAI-ARIA)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Role {
    // Document structure
    Document,
    DocumentFrame,
    Heading,
    Paragraph,
    List,
    ListItem,
    Table,
    TableCell,
    TableRow,
    TableHeader,
    TableRowHeader,
    TableColumnHeader,
    TableSummary,
    TableCaption,
    TableDescription,
    Region,
    Landmark,
    Banner,
    Complementary,
    ContentInfo,
    Form,
    Main,
    Navigation,
    Search,
    Application,
    Article,
    Section,
    Group,
    Generic,

    // Interactive widgets
    Button,
    CheckBox,
    RadioButton,
    ToggleButton,
    Switch,
    Slider,
    SpinButton,
    ProgressBar,
    ScrollBar,
    Tab,
    TabList,
    TabPanel,
    Menu,
    MenuBar,
    MenuItem,
    MenuItemCheckbox,
    MenuItemRadio,
    PopupMenu,
    ComboBox,
    ListBox,
    ListItemOption,
    Tree,
    TreeItem,
    TreeGrid,
    Grid,
    GridCell,
    ColumnHeader,
    RowHeader,
    Toolbar,
    ToolBar,
    StatusBar,
    ScrollPane,
    Viewport,
    Canvas,
    Chart,
    Diagram,
    Graphic,
    Image,
    Math,
    Link,
    Separator,
    Divider,

    // Form controls
    TextBox,
    TextField,
    PasswordField,
    SearchBox,
    TextArea,
    RichEdit,
    DateTime,
    Date,
    Time,
    ColorWell,
    FileChooser,
    ColorPicker,
    DatePicker,
    TimePicker,
    DateTimePicker,

    // Windows and dialogs
    Window,
    Dialog,
    AlertDialog,
    Alert,
    Tooltip,
    Popup,
    Popover,
    Modal,
    NonModalDialog,
    MessageDialog,
    FileDialog,
    ColorDialog,
    FontDialog,
    PrintDialog,
    PageSetupDialog,
    FindDialog,
    ReplaceDialog,
    PreferencesDialog,
    AboutDialog,
    SplashScreen,
    Notification,
    Toast,
    Snackbar,

    // Desktop
    Desktop,
    DesktopIcon,
    DesktopFrame,
    Panel,
    Dock,
    Taskbar,
    SystemTray,
    Applet,
    Indicator,
    Launcher,
    QuickLaunch,
    StartMenu,
    ApplicationMenu,
    ContextMenu,
    DropDownMenu,
    PullDownMenu,
    MenuBar,
    ToolTip,
    BalloonHelp,

    // Accessibility-specific
    Alert,
    Log,
    Marquee,
    Timer,
    Status,
    ProgressBar,
    Slider,
    SpinButton,
    Separator,
    Slider,
    Terminal,
    Console,
    Shell,
    CommandLine,

    // Custom
    Unknown,
    Custom(u32),
}

impl Role {
    /// Get role name as string
    pub fn name(&self) -> &'static str {
        match self {
            Role::Document => "document",
            Role::DocumentFrame => "document-frame",
            Role::Heading => "heading",
            Role::Paragraph => "paragraph",
            Role::List => "list",
            Role::ListItem => "listitem",
            Role::Table => "table",
            Role::TableCell => "cell",
            Role::TableRow => "row",
            Role::TableHeader => "header",
            Role::TableRowHeader => "rowheader",
            Role::TableColumnHeader => "columnheader",
            Role::TableSummary => "summary",
            Role::TableCaption => "caption",
            Role::TableDescription => "description",
            Role::Region => "region",
            Role::Landmark => "landmark",
            Role::Banner => "banner",
            Role::Complementary => "complementary",
            Role::ContentInfo => "contentinfo",
            Role::Form => "form",
            Role::Main => "main",
            Role::Navigation => "navigation",
            Role::Search => "search",
            Role::Application => "application",
            Role::Article => "article",
            Role::Section => "section",
            Role::Group => "group",
            Role::Generic => "generic",
            Role::Button => "button",
            Role::CheckBox => "checkbox",
            Role::RadioButton => "radio",
            Role::ToggleButton => "toggle",
            Role::Switch => "switch",
            Role::Slider => "slider",
            Role::SpinButton => "spinbutton",
            Role::ProgressBar => "progressbar",
            Role::ScrollBar => "scrollbar",
            Role::Tab => "tab",
            Role::TabList => "tablist",
            Role::TabPanel => "tabpanel",
            Role::Menu => "menu",
            Role::MenuBar => "menubar",
            Role::MenuItem => "menuitem",
            Role::MenuItemCheckbox => "menuitemcheckbox",
            Role::MenuItemRadio => "menuitemradio",
            Role::PopupMenu => "popupmenu",
            Role::ComboBox => "combobox",
            Role::ListBox => "listbox",
            Role::ListItemOption => "option",
            Role::Tree => "tree",
            Role::TreeItem => "treeitem",
            Role::TreeGrid => "treegrid",
            Role::Grid => "grid",
            Role::GridCell => "gridcell",
            Role::ColumnHeader => "columnheader",
            Role::RowHeader => "rowheader",
            Role::Toolbar => "toolbar",
            Role::ToolBar => "toolbar",
            Role::StatusBar => "statusbar",
            Role::ScrollPane => "scrollpane",
            Role::Viewport => "viewport",
            Role::Canvas => "canvas",
            Role::Chart => "chart",
            Role::Diagram => "diagram",
            Role::Graphic => "graphic",
            Role::Image => "image",
            Role::Math => "math",
            Role::Link => "link",
            Role::Separator => "separator",
            Role::Divider => "divider",
            Role::TextBox => "textbox",
            Role::TextField => "textfield",
            Role::PasswordField => "password",
            Role::SearchBox => "searchbox",
            Role::TextArea => "textarea",
            Role::RichEdit => "richedit",
            Role::DateTime => "datetime",
            Role::Date => "date",
            Role::Time => "time",
            Role::ColorWell => "colorwell",
            Role::FileChooser => "filechooser",
            Role::ColorPicker => "colorpicker",
            Role::DatePicker => "datepicker",
            Role::TimePicker => "timepicker",
            Role::DateTimePicker => "datetimepicker",
            Role::Window => "window",
            Role::Dialog => "dialog",
            Role::AlertDialog => "alertdialog",
            Role::Alert => "alert",
            Role::Tooltip => "tooltip",
            Role::Popup => "popup",
            Role::Popover => "popover",
            Role::Modal => "modal",
            Role::NonModalDialog => "nonmodaldialog",
            Role::MessageDialog => "messagedialog",
            Role::FileDialog => "filedialog",
            Role::ColorDialog => "colordialog",
            Role::FontDialog => "fontdialog",
            Role::PrintDialog => "printdialog",
            Role::PageSetupDialog => "pagesetupdialog",
            Role::FindDialog => "finddialog",
            Role::ReplaceDialog => "replacedialog",
            Role::PreferencesDialog => "preferencesdialog",
            Role::AboutDialog => "aboutdialog",
            Role::SplashScreen => "splashscreen",
            Role::Notification => "notification",
            Role::Toast => "toast",
            Role::Snackbar => "snackbar",
            Role::Desktop => "desktop",
            Role::DesktopIcon => "desktopicon",
            Role::DesktopFrame => "desktopframe",
            Role::Panel => "panel",
            Role::Dock => "dock",
            Role::Taskbar => "taskbar",
            Role::SystemTray => "systemtray",
            Role::Applet => "applet",
            Role::Indicator => "indicator",
            Role::Launcher => "launcher",
            Role::QuickLaunch => "quicklaunch",
            Role::StartMenu => "startmenu",
            Role::ApplicationMenu => "applicationmenu",
            Role::ContextMenu => "contextmenu",
            Role::DropDownMenu => "dropdownmenu",
            Role::PullDownMenu => "pulldownmenu",
            Role::MenuBar => "menubar",
            Role::ToolTip => "tooltip",
            Role::BalloonHelp => "balloonhelp",
            Role::Terminal => "terminal",
            Role::Console => "console",
            Role::Shell => "shell",
            Role::CommandLine => "commandline",
            Role::Unknown => "unknown",
            Role::Custom(_) => "custom",
        }
    }

    /// Check if role is a widget (interactive)
    pub fn is_widget(&self) -> bool {
        matches!(
            self,
            Role::Button
                | Role::CheckBox
                | Role::RadioButton
                | Role::ToggleButton
                | Role::Switch
                | Role::Slider
                | Role::SpinButton
                | Role::ProgressBar
                | Role::ScrollBar
                | Role::Tab
                | Role::ComboBox
                | Role::ListBox
                | Role::Tree
                | Role::Grid
                | Role::TextBox
                | Role::TextField
                | Role::PasswordField
                | Role::SearchBox
                | Role::TextArea
                | Role::RichEdit
                | Role::ColorPicker
                | Role::DatePicker
                | Role::TimePicker
                | Role::DateTimePicker
        )
    }

    /// Check if role is a container
    pub fn is_container(&self) -> bool {
        matches!(
            self,
            Role::Document
                | Role::DocumentFrame
                | Role::List
                | Role::Table
                | Role::TableRow
                | Role::Menu
                | Role::MenuBar
                | Role::PopupMenu
                | Role::ListBox
                | Role::Tree
                | Role::TreeGrid
                | Role::Grid
                | Role::Toolbar
                | Role::TabList
                | Role::Panel
                | Role::Dock
                | Role::Taskbar
                | Role::Window
                | Role::Dialog
                | Role::Application
                | Role::Article
                | Role::Section
                | Role::Group
        )
    }

    /// Check if role is a landmark
    pub fn is_landmark(&self) -> bool {
        matches!(
            self,
            Role::Banner
                | Role::Complementary
                | Role::ContentInfo
                | Role::Form
                | Role::Main
                | Role::Navigation
                | Role::Search
                | Role::Region
                | Role::Landmark
        )
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name())
    }
}

impl From<u32> for Role {
    fn from(value: u32) -> Self {
        // AT-SPI role constants
        match value {
            0x01 => Role::Document,
            0x02 => Role::DocumentFrame,
            0x03 => Role::Heading,
            0x04 => Role::Paragraph,
            0x05 => Role::List,
            0x06 => Role::ListItem,
            0x07 => Role::Table,
            0x08 => Role::TableCell,
            0x09 => Role::TableRow,
            0x0A => Role::TableHeader,
            0x0B => Role::TableRowHeader,
            0x0C => Role::TableColumnHeader,
            0x0D => Role::TableSummary,
            0x0E => Role::TableCaption,
            0x0F => Role::TableDescription,
            0x10 => Role::Region,
            0x11 => Role::Landmark,
            0x12 => Role::Banner,
            0x13 => Role::Complementary,
            0x14 => Role::ContentInfo,
            0x15 => Role::Form,
            0x16 => Role::Main,
            0x17 => Role::Navigation,
            0x18 => Role::Search,
            0x19 => Role::Application,
            0x1A => Role::Article,
            0x1B => Role::Section,
            0x1C => Role::Group,
            0x1D => Role::Generic,
            0x1E => Role::Button,
            0x1F => Role::CheckBox,
            0x20 => Role::RadioButton,
            0x21 => Role::ToggleButton,
            0x22 => Role::Switch,
            0x23 => Role::Slider,
            0x24 => Role::SpinButton,
            0x25 => Role::ProgressBar,
            0x26 => Role::ScrollBar,
            0x27 => Role::Tab,
            0x28 => Role::TabList,
            0x29 => Role::TabPanel,
            0x2A => Role::Menu,
            0x2B => Role::MenuBar,
            0x2C => Role::MenuItem,
            0x2D => Role::MenuItemCheckbox,
            0x2E => Role::MenuItemRadio,
            0x2F => Role::PopupMenu,
            0x30 => Role::ComboBox,
            0x31 => Role::ListBox,
            0x32 => Role::ListItemOption,
            0x33 => Role::Tree,
            0x34 => Role::TreeItem,
            0x35 => Role::TreeGrid,
            0x36 => Role::Grid,
            0x37 => Role::GridCell,
            0x38 => Role::ColumnHeader,
            0x39 => Role::RowHeader,
            0x3A => Role::Toolbar,
            0x3B => Role::StatusBar,
            0x3C => Role::ScrollPane,
            0x3D => Role::Viewport,
            0x3E => Role::Canvas,
            0x3F => Role::Chart,
            0x40 => Role::Diagram,
            0x41 => Role::Graphic,
            0x42 => Role::Image,
            0x43 => Role::Math,
            0x44 => Role::Link,
            0x45 => Role::Separator,
            0x46 => Role::Divider,
            0x47 => Role::TextBox,
            0x48 => Role::TextField,
            0x49 => Role::PasswordField,
            0x4A => Role::SearchBox,
            0x4B => Role::TextArea,
            0x4C => Role::RichEdit,
            0x4D => Role::DateTime,
            0x4E => Role::Date,
            0x4F => Role::Time,
            0x50 => Role::ColorWell,
            0x51 => Role::FileChooser,
            0x52 => Role::ColorPicker,
            0x53 => Role::DatePicker,
            0x54 => Role::TimePicker,
            0x55 => Role::DateTimePicker,
            0x56 => Role::Window,
            0x57 => Role::Dialog,
            0x58 => Role::AlertDialog,
            0x59 => Role::Alert,
            0x5A => Role::Tooltip,
            0x5B => Role::Popup,
            0x5C => Role::Popover,
            0x5D => Role::Modal,
            0x5E => Role::NonModalDialog,
            0x5F => Role::MessageDialog,
            0x60 => Role::FileDialog,
            0x61 => Role::ColorDialog,
            0x62 => Role::FontDialog,
            0x63 => Role::PrintDialog,
            0x64 => Role::PageSetupDialog,
            0x65 => Role::FindDialog,
            0x66 => Role::ReplaceDialog,
            0x67 => Role::PreferencesDialog,
            0x68 => Role::AboutDialog,
            0x69 => Role::SplashScreen,
            0x6A => Role::Notification,
            0x6B => Role::Toast,
            0x6C => Role::Snackbar,
            0x6D => Role::Desktop,
            0x6E => Role::DesktopIcon,
            0x6F => Role::DesktopFrame,
            0x70 => Role::Panel,
            0x71 => Role::Dock,
            0x72 => Role::Taskbar,
            0x73 => Role::SystemTray,
            0x74 => Role::Applet,
            0x75 => Role::Indicator,
            0x76 => Role::Launcher,
            0x77 => Role::QuickLaunch,
            0x78 => Role::StartMenu,
            0x79 => Role::ApplicationMenu,
            0x7A => Role::ContextMenu,
            0x7B => Role::DropDownMenu,
            0x7C => Role::PullDownMenu,
            0x7D => Role::MenuBar,
            0x7E => Role::ToolTip,
            0x7F => Role::BalloonHelp,
            0x80 => Role::Terminal,
            0x81 => Role::Console,
            0x82 => Role::Shell,
            0x83 => Role::CommandLine,
            v => Role::Custom(v),
        }
    }
}

/// Accessibility states (aligned with AT-SPI/WAI-ARIA)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum State {
    // General states
    Active,
    Armed,
    Busy,
    Checked,
    Collapsed,
    Defunct,
    Editable,
    Enabled,
    Expandable,
    Expanded,
    Focusable,
    Focused,
    Horizontal,
    Iconified,
    Modal,
    MultiLine,
    Multiselectable,
    Opaque,
    Pressed,
    Resizable,
    Selectable,
    Selected,
    Sensitive,
    Showing,
    SingleLine,
    Stale,
    Transient,
    Vertical,
    Visible,
    Visited,
    ManagingDescendants,

    // Widget states
    Required,
    Invalid,
    ReadOnly,
    Disabled,
    Hidden,
    Offscreen,
    Protected,
    Default,
    Indeterminate,
    Truncated,
    AutoSelect,
    HasPopup,

    // Live region states
    Live,
    Polite,
    Assertive,
    Atomic,
    Relevant,

    // Window states
    Maximized,
    Minimized,
    Fullscreen,
    Above,
    Below,
    Sticky,
    SkipTaskbar,
    SkipPager,
    Urgency,
    DemandsAttention,

    // Custom
    Unknown,
    Custom(u32),
}

impl State {
    pub fn name(&self) -> &'static str {
        match self {
            State::Active => "active",
            State::Armed => "armed",
            State::Busy => "busy",
            State::Checked => "checked",
            State::Collapsed => "collapsed",
            State::Defunct => "defunct",
            State::Editable => "editable",
            State::Enabled => "enabled",
            State::Expandable => "expandable",
            State::Expanded => "expanded",
            State::Focusable => "focusable",
            State::Focused => "focused",
            State::Horizontal => "horizontal",
            State::Iconified => "iconified",
            State::Modal => "modal",
            State::MultiLine => "multiline",
            State::Multiselectable => "multiselectable",
            State::Opaque => "opaque",
            State::Pressed => "pressed",
            State::Resizable => "resizable",
            State::Selectable => "selectable",
            State::Selected => "selected",
            State::Sensitive => "sensitive",
            State::Showing => "showing",
            State::SingleLine => "singleline",
            State::Stale => "stale",
            State::Transient => "transient",
            State::Vertical => "vertical",
            State::Visible => "visible",
            State::Visited => "visited",
            State::ManagingDescendants => "managing-descendants",
            State::Required => "required",
            State::Invalid => "invalid",
            State::ReadOnly => "readonly",
            State::Disabled => "disabled",
            State::Hidden => "hidden",
            State::Offscreen => "offscreen",
            State::Protected => "protected",
            State::Default => "default",
            State::Indeterminate => "indeterminate",
            State::Truncated => "truncated",
            State::AutoSelect => "autoselect",
            State::HasPopup => "haspopup",
            State::Live => "live",
            State::Polite => "polite",
            State::Assertive => "assertive",
            State::Atomic => "atomic",
            State::Relevant => "relevant",
            State::Maximized => "maximized",
            State::Minimized => "minimized",
            State::Fullscreen => "fullscreen",
            State::Above => "above",
            State::Below => "below",
            State::Sticky => "sticky",
            State::SkipTaskbar => "skiptaskbar",
            State::SkipPager => "skippager",
            State::Urgency => "urgency",
            State::DemandsAttention => "demandsattention",
            State::Unknown => "unknown",
            State::Custom(_) => "custom",
        }
    }
}

impl fmt::Display for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name())
    }
}

impl From<u32> for State {
    fn from(value: u32) -> Self {
        match value {
            0x01 => State::Active,
            0x02 => State::Armed,
            0x03 => State::Busy,
            0x04 => State::Checked,
            0x05 => State::Collapsed,
            0x06 => State::Defunct,
            0x07 => State::Editable,
            0x08 => State::Enabled,
            0x09 => State::Expandable,
            0x0A => State::Expanded,
            0x0B => State::Focusable,
            0x0C => State::Focused,
            0x0D => State::Horizontal,
            0x0E => State::Iconified,
            0x0F => State::Modal,
            0x10 => State::MultiLine,
            0x11 => State::Multiselectable,
            0x12 => State::Opaque,
            0x13 => State::Pressed,
            0x14 => State::Resizable,
            0x15 => State::Selectable,
            0x16 => State::Selected,
            0x17 => State::Sensitive,
            0x18 => State::Showing,
            0x19 => State::SingleLine,
            0x1A => State::Stale,
            0x1B => State::Transient,
            0x1C => State::Vertical,
            0x1D => State::Visible,
            0x1E => State::Visited,
            0x1F => State::ManagingDescendants,
            0x20 => State::Required,
            0x21 => State::Invalid,
            0x22 => State::ReadOnly,
            0x23 => State::Disabled,
            0x24 => State::Hidden,
            0x25 => State::Offscreen,
            0x26 => State::Protected,
            0x27 => State::Default,
            0x28 => State::Indeterminate,
            0x29 => State::Truncated,
            0x2A => State::AutoSelect,
            0x2B => State::HasPopup,
            0x2C => State::Live,
            0x2D => State::Polite,
            0x2E => State::Assertive,
            0x2F => State::Atomic,
            0x30 => State::Relevant,
            0x31 => State::Maximized,
            0x32 => State::Minimized,
            0x33 => State::Fullscreen,
            0x34 => State::Above,
            0x35 => State::Below,
            0x36 => State::Sticky,
            0x37 => State::SkipTaskbar,
            0x38 => State::SkipPager,
            0x39 => State::Urgency,
            0x3A => State::DemandsAttention,
            v => State::Custom(v),
        }
    }
}

/// Accessibility relations
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Relation {
    // Label/Description
    LabelFor,
    LabelledBy,
    DescribedBy,
    DescriptionFor,
    DetailsFor,
    Details,

    // Structure
    Parent,
    Child,
    Sibling,
    FirstChild,
    LastChild,
    PreviousSibling,
    NextSibling,
    MemberOf,
    Controls,
    ControlledBy,
    FlowsTo,
    FlowsFrom,
    SubWindowOf,
    SubWindow,
    Embeds,
    EmbeddedBy,
    PopupFor,
    Popup,

    // Navigation
    Next,
    Previous,
    First,
    Last,

    // Selection
    Selection,
    SelectedBy,

    // State
    Causes,
    CausedBy,

    // Custom
    Unknown,
    Custom(u32),
}

impl Relation {
    pub fn name(&self) -> &'static str {
        match self {
            Relation::LabelFor => "label-for",
            Relation::LabelledBy => "labelled-by",
            Relation::DescribedBy => "described-by",
            Relation::DescriptionFor => "description-for",
            Relation::DetailsFor => "details-for",
            Relation::Details => "details",
            Relation::Parent => "parent",
            Relation::Child => "child",
            Relation::Sibling => "sibling",
            Relation::FirstChild => "first-child",
            Relation::LastChild => "last-child",
            Relation::PreviousSibling => "previous-sibling",
            Relation::NextSibling => "next-sibling",
            Relation::MemberOf => "member-of",
            Relation::Controls => "controls",
            Relation::ControlledBy => "controlled-by",
            Relation::FlowsTo => "flows-to",
            Relation::FlowsFrom => "flows-from",
            Relation::SubWindowOf => "subwindow-of",
            Relation::SubWindow => "subwindow",
            Relation::Embeds => "embeds",
            Relation::EmbeddedBy => "embedded-by",
            Relation::PopupFor => "popup-for",
            Relation::Popup => "popup",
            Relation::Next => "next",
            Relation::Previous => "previous",
            Relation::First => "first",
            Relation::Last => "last",
            Relation::Selection => "selection",
            Relation::SelectedBy => "selected-by",
            Relation::Causes => "causes",
            Relation::CausedBy => "caused-by",
            Relation::Unknown => "unknown",
            Relation::Custom(_) => "custom",
        }
    }
}

impl fmt::Display for Relation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name())
    }
}

/// Coordinate rectangle
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    pub fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self { x, y, width, height }
    }

    pub fn empty() -> Self {
        Self { x: 0, y: 0, width: 0, height: 0 }
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.width as i32 &&
        y >= self.y && y < self.y + self.height as i32
    }

    pub fn intersects(&self, other: &Rect) -> bool {
        self.x < other.x + other.width as i32 &&
        self.x + self.width as i32 > other.x &&
        self.y < other.y + other.height as i32 &&
        self.y + self.height as i32 > other.y
    }

    pub fn union(&self, other: &Rect) -> Rect {
        let x1 = self.x.min(other.x);
        let y1 = self.y.min(other.y);
        let x2 = (self.x + self.width as i32).max(other.x + other.width as i32);
        let y2 = (self.y + self.height as i32).max(other.y + other.height as i32);
        Rect::new(x1, y1, (x2 - x1) as u32, (y2 - y1) as u32)
    }
}

/// Point
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// Size
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

impl Size {
    pub fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }
}

/// Text attribute
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextAttribute {
    pub name: String,
    pub value: String,
    pub start: u32,
    pub end: u32,
}

/// Text range
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextRange {
    pub start: u32,
    pub end: u32,
    pub text: String,
    pub attributes: Vec<TextAttribute>,
}

/// Accessible object info
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessibleInfo {
    pub id: String,
    pub role: Role,
    pub states: Vec<State>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub bounds: Rect,
    pub parent: Option<String>,
    pub children: Vec<String>,
    pub relations: Vec<(Relation, String)>,
    pub attributes: HashMap<String, String>,
    pub app_name: String,
    pub window_title: String,
}

/// Action info
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionInfo {
    pub name: String,
    pub description: String,
    pub key_binding: Option<String>,
}

/// Selection info
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelectionInfo {
    pub selected: Vec<String>,
    pub selectable: Vec<String>,
    pub multiple: bool,
    pub required: bool,
}

/// Table info
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TableInfo {
    pub rows: u32,
    pub columns: u32,
    pub row_headers: Vec<String>,
    pub column_headers: Vec<String>,
    pub caption: Option<String>,
    pub summary: Option<String>,
    pub description: Option<String>,
}

/// Value info
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValueInfo {
    pub value: f64,
    pub minimum: f64,
    pub maximum: f64,
    pub step: f64,
    pub text: Option<String>,
}

/// Document info
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentInfo {
    pub locale: String,
    pub attributes: HashMap<String, String>,
}

/// Image info
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageInfo {
    pub description: Option<String>,
    pub locale: String,
    pub size: Size,
}

/// Hyperlink info
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HyperlinkInfo {
    pub uri: String,
    pub text: String,
    pub start_index: u32,
    pub end_index: u32,
    pub object_id: String,
}

/// Hypertext info
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HypertextInfo {
    pub links: Vec<HyperlinkInfo>,
    pub link_count: u32,
}

/// Editable text info
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditableTextInfo {
    pub text: String,
    pub caret_offset: u32,
    pub selection_start: u32,
    pub selection_end: u32,
    pub attributes: Vec<TextAttribute>,
}

/// Action names (standardized)
pub mod action_names {
    pub const CLICK: &str = "click";
    pub const PRESS: &str = "press";
    pub const RELEASE: &str = "release";
    pub const TOGGLE: &str = "toggle";
    pub const SELECT: &str = "select";
    pub const UNSELECT: &str = "unselect";
    pub const EXPAND: &str = "expand";
    pub const COLLAPSE: &str = "collapse";
    pub const SCROLL_UP: &str = "scroll-up";
    pub const SCROLL_DOWN: &str = "scroll-down";
    pub const SCROLL_LEFT: &str = "scroll-left";
    pub const SCROLL_RIGHT: &str = "scroll-right";
    pub const MOVE_UP: &str = "move-up";
    pub const MOVE_DOWN: &str = "move-down";
    pub const MOVE_LEFT: &str = "move-left";
    pub const MOVE_RIGHT: &str = "move-right";
    pub const PAGE_UP: &str = "page-up";
    pub const PAGE_DOWN: &str = "page-down";
    pub const HOME: &str = "home";
    pub const END: &str = "end";
    pub const INCREMENT: &str = "increment";
    pub const DECREMENT: &str = "decrement";
    pub const SET_VALUE: &str = "set-value";
    pub const GET_VALUE: &str = "get-value";
    pub const ACTIVATE: &str = "activate";
    pub const DEACTIVATE: &str = "deactivate";
    pub const SHOW_MENU: &str = "show-menu";
    pub const HIDE_MENU: &str = "hide-menu";
    pub const NEXT: &str = "next";
    pub const PREVIOUS: &str = "previous";
    pub const FIRST: &str = "first";
    pub const LAST: &str = "last";
}

/// State names (for AT-SPI compatibility)
pub mod state_names {
    pub const ACTIVE: &str = "active";
    pub const ARMED: &str = "armed";
    pub const BUSY: &str = "busy";
    pub const CHECKED: &str = "checked";
    pub const COLLAPSED: &str = "collapsed";
    pub const DEFUNCT: &str = "defunct";
    pub const EDITABLE: &str = "editable";
    pub const ENABLED: &str = "enabled";
    pub const EXPANDABLE: &str = "expandable";
    pub const EXPANDED: &str = "expanded";
    pub const FOCUSABLE: &str = "focusable";
    pub const FOCUSED: &str = "focused";
    pub const HORIZONTAL: &str = "horizontal";
    pub const ICONIFIED: &str = "iconified";
    pub const MODAL: &str = "modal";
    pub const MULTI_LINE: &str = "multi-line";
    pub const MULTISELECTABLE: &str = "multiselectable";
    pub const OPAQUE: &str = "opaque";
    pub const PRESSED: &str = "pressed";
    pub const RESIZABLE: &str = "resizable";
    pub const SELECTABLE: &str = "selectable";
    pub const SELECTED: &str = "selected";
    pub const SENSITIVE: &str = "sensitive";
    pub const SHOWING: &str = "showing";
    pub const SINGLE_LINE: &str = "single-line";
    pub const STALE: &str = "stale";
    pub const TRANSIENT: &str = "transient";
    pub const VERTICAL: &str = "vertical";
    pub const VISIBLE: &str = "visible";
    pub const VISITED: &str = "visited";
    pub const MANAGING_DESCENDANTS: &str = "managing-descendants";
}

/// Role names (for AT-SPI compatibility)
pub mod role_names {
    pub const DOCUMENT: &str = "document";
    pub const DOCUMENT_FRAME: &str = "document-frame";
    pub const HEADING: &str = "heading";
    pub const PARAGRAPH: &str = "paragraph";
    pub const LIST: &str = "list";
    pub const LIST_ITEM: &str = "list-item";
    pub const TABLE: &str = "table";
    pub const TABLE_CELL: &str = "table-cell";
    pub const TABLE_ROW: &str = "table-row";
    pub const TABLE_HEADER: &str = "table-header";
    pub const TABLE_ROW_HEADER: &str = "table-row-header";
    pub const TABLE_COLUMN_HEADER: &str = "table-column-header";
    pub const TABLE_SUMMARY: &str = "table-summary";
    pub const TABLE_CAPTION: &str = "table-caption";
    pub const TABLE_DESCRIPTION: &str = "table-description";
    pub const REGION: &str = "region";
    pub const LANDMARK: &str = "landmark";
    pub const BANNER: &str = "banner";
    pub const COMPLEMENTARY: &str = "complementary";
    pub const CONTENT_INFO: &str = "content-info";
    pub const FORM: &str = "form";
    pub const MAIN: &str = "main";
    pub const NAVIGATION: &str = "navigation";
    pub const SEARCH: &str = "search";
    pub const APPLICATION: &str = "application";
    pub const ARTICLE: &str = "article";
    pub const SECTION: &str = "section";
    pub const GROUP: &str = "group";
    pub const GENERIC: &str = "generic";
    pub const BUTTON: &str = "button";
    pub const CHECK_BOX: &str = "check-box";
    pub const RADIO_BUTTON: &str = "radio-button";
    pub const TOGGLE_BUTTON: &str = "toggle-button";
    pub const SWITCH: &str = "switch";
    pub const SLIDER: &str = "slider";
    pub const SPIN_BUTTON: &str = "spin-button";
    pub const PROGRESS_BAR: &str = "progress-bar";
    pub const SCROLL_BAR: &str = "scroll-bar";
    pub const TAB: &str = "tab";
    pub const TAB_LIST: &str = "tab-list";
    pub const TAB_PANEL: &str = "tab-panel";
    pub const MENU: &str = "menu";
    pub const MENU_BAR: &str = "menu-bar";
    pub const MENU_ITEM: &str = "menu-item";
    pub const MENU_ITEM_CHECKBOX: &str = "menu-item-checkbox";
    pub const MENU_ITEM_RADIO: &str = "menu-item-radio";
    pub const POPUP_MENU: &str = "popup-menu";
    pub const COMBO_BOX: &str = "combo-box";
    pub const LIST_BOX: &str = "list-box";
    pub const LIST_ITEM_OPTION: &str = "list-item-option";
    pub const TREE: &str = "tree";
    pub const TREE_ITEM: &str = "tree-item";
    pub const TREE_GRID: &str = "tree-grid";
    pub const GRID: &str = "grid";
    pub const GRID_CELL: &str = "grid-cell";
    pub const COLUMN_HEADER: &str = "column-header";
    pub const ROW_HEADER: &str = "row-header";
    pub const TOOLBAR: &str = "toolbar";
    pub const STATUS_BAR: &str = "status-bar";
    pub const SCROLL_PANE: &str = "scroll-pane";
    pub const VIEWPORT: &str = "viewport";
    pub const CANVAS: &str = "canvas";
    pub const CHART: &str = "chart";
    pub const DIAGRAM: &str = "diagram";
    pub const GRAPHIC: &str = "graphic";
    pub const IMAGE: &str = "image";
    pub const MATH: &str = "math";
    pub const LINK: &str = "link";
    pub const SEPARATOR: &str = "separator";
    pub const DIVIDER: &str = "divider";
    pub const TEXT_BOX: &str = "text-box";
    pub const TEXT_FIELD: &str = "text-field";
    pub const PASSWORD_FIELD: &str = "password-field";
    pub const SEARCH_BOX: &str = "search-box";
    pub const TEXT_AREA: &str = "text-area";
    pub const RICH_EDIT: &str = "rich-edit";
    pub const DATE_TIME: &str = "date-time";
    pub const DATE: &str = "date";
    pub const TIME: &str = "time";
    pub const COLOR_WELL: &str = "color-well";
    pub const FILE_CHOOSER: &str = "file-chooser";
    pub const COLOR_PICKER: &str = "color-picker";
    pub const DATE_PICKER: &str = "date-picker";
    pub const TIME_PICKER: &str = "time-picker";
    pub const DATE_TIME_PICKER: &str = "date-time-picker";
    pub const WINDOW: &str = "window";
    pub const DIALOG: &str = "dialog";
    pub const ALERT_DIALOG: &str = "alert-dialog";
    pub const ALERT: &str = "alert";
    pub const TOOLTIP: &str = "tooltip";
    pub const POPUP: &str = "popup";
    pub const POPOVER: &str = "popover";
    pub const MODAL: &str = "modal";
    pub const NON_MODAL_DIALOG: &str = "non-modal-dialog";
    pub const MESSAGE_DIALOG: &str = "message-dialog";
    pub const FILE_DIALOG: &str = "file-dialog";
    pub const COLOR_DIALOG: &str = "color-dialog";
    pub const FONT_DIALOG: &str = "font-dialog";
    pub const PRINT_DIALOG: &str = "print-dialog";
    pub const PAGE_SETUP_DIALOG: &str = "page-setup-dialog";
    pub const FIND_DIALOG: &str = "find-dialog";
    pub const REPLACE_DIALOG: &str = "replace-dialog";
    pub const PREFERENCES_DIALOG: &str = "preferences-dialog";
    pub const ABOUT_DIALOG: &str = "about-dialog";
    pub const SPLASH_SCREEN: &str = "splash-screen";
    pub const NOTIFICATION: &str = "notification";
    pub const TOAST: &str = "toast";
    pub const SNACKBAR: &str = "snackbar";
    pub const DESKTOP: &str = "desktop";
    pub const DESKTOP_ICON: &str = "desktop-icon";
    pub const DESKTOP_FRAME: &str = "desktop-frame";
    pub const PANEL: &str = "panel";
    pub const DOCK: &str = "dock";
    pub const TASKBAR: &str = "taskbar";
    pub const SYSTEM_TRAY: &str = "system-tray";
    pub const APPLET: &str = "applet";
    pub const INDICATOR: &str = "indicator";
    pub const LAUNCHER: &str = "launcher";
    pub const QUICK_LAUNCH: &str = "quick-launch";
    pub const START_MENU: &str = "start-menu";
    pub const APPLICATION_MENU: &str = "application-menu";
    pub const CONTEXT_MENU: &str = "context-menu";
    pub const DROP_DOWN_MENU: &str = "drop-down-menu";
    pub const PULL_DOWN_MENU: &str = "pull-down-menu";
    pub const MENU_BAR: &str = "menu-bar";
    pub const TOOL_TIP: &str = "tool-tip";
    pub const BALLOON_HELP: &str = "balloon-help";
    pub const TERMINAL: &str = "terminal";
    pub const CONSOLE: &str = "console";
    pub const SHELL: &str = "shell";
    pub const COMMAND_LINE: &str = "command-line";
}