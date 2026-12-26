//! Toolbar and panel icons: one outline set, drawn on a 24×24 grid with
//! rounded ends, in the color of the text (or the accent when a tool is
//! on). Original drawings that echo the familiar meaning (page, folder,
//! disk, printer...), not copies of any product's artwork.
//!
//! Each icon is rendered at the screen's real pixel size with tiny-skia and
//! kept as a white texture, then tinted when painted, so it stays crisp at
//! any zoom and follows light, dark and the accent.

use std::collections::HashMap;
use std::sync::Mutex;

use eframe::egui::{self, Color32, Painter, Rect, pos2};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Icon {
    New,
    Open,
    Save,
    Print,
    Preview,
    Cut,
    Copy,
    Paste,
    Undo,
    Redo,
    FillColor,
    LineColor,
    Help,
    Sun,
    Moon,
    // panel sections
    Sparkle,
    Picture,
    Letter,
    Wand,
    Seal,
    Camera,
    Pencil,
    Contacts,
    Flag,
    Cloud,
    ZoomIn,
    ZoomOut,
    // the formatting bar
    AlignLeft,
    AlignCenter,
    AlignRight,
    AlignJustify,
    AlignTop,
    AlignMiddle,
    AlignBottom,
    Fit,
    Settings,
    // window buttons and small marks
    Minimize,
    Maximize,
    Close,
    ChevronDown,
    ChevronUp,
    Plus,
    Minus,
    Search,
    // the tools in the sidebar
    TextBox,
    TextCircle,
    Envelope,
    Arc,
    Corners,
    Bubble,
    Shadow,
    Glow,
    Frame,
    Opacity,
    Drop,
    Flourish,
    InitialCap,
    Number,
    Signature,
    Border,
    Replace,
    Crop,
    Eye,
    Line,
    Rectangle,
    Oval,
    Star,
    Heart,
    Shapes,
    Group,
    Ungroup,
    Book,
    Bell,
    Calendar,
    Download,
    PageSetup,
    Font,
    NewTab,
    Palette,
    Menu,
    Lock,
    Unlock,
    Pin,
    ChevronLeft,
    ChevronRight,
    Eyedropper,
    Bandage,
    TurnLeft,
    TurnRight,
    Check,
    More,
    Lasso,
    RemoveBg,
    Resize,
    Portrait,
    Landscape,
    Bug,
    Bulb,
    Share,
    Ruler,
    Elements,
    Grid,
    Table,
    Gradient,
    LineSpacing,
    Arrow,
    Lightning,
    Trash,
    FlipH,
    FlipV,
    AddPage,
    Duplicate,
    SelectAll,
    Device,
    Guides,
    Solid,
}

/// Every icon, for the component sheet and tests.
pub const ALL: &[Icon] = &[
    Icon::New,
    Icon::Open,
    Icon::Save,
    Icon::Print,
    Icon::Preview,
    Icon::Cut,
    Icon::Copy,
    Icon::Paste,
    Icon::Undo,
    Icon::Redo,
    Icon::FillColor,
    Icon::LineColor,
    Icon::Help,
    Icon::Sun,
    Icon::Moon,
    Icon::Sparkle,
    Icon::Picture,
    Icon::Letter,
    Icon::Wand,
    Icon::Seal,
    Icon::Camera,
    Icon::Pencil,
    Icon::Contacts,
    Icon::Flag,
    Icon::Cloud,
    Icon::ZoomIn,
    Icon::ZoomOut,
    Icon::AlignLeft,
    Icon::AlignCenter,
    Icon::AlignRight,
    Icon::AlignJustify,
    Icon::AlignTop,
    Icon::AlignMiddle,
    Icon::AlignBottom,
    Icon::Fit,
    Icon::Settings,
    Icon::Minimize,
    Icon::Maximize,
    Icon::Close,
    Icon::ChevronDown,
    Icon::ChevronUp,
    Icon::Plus,
    Icon::Minus,
    Icon::Search,
    Icon::TextBox,
    Icon::TextCircle,
    Icon::Envelope,
    Icon::Arc,
    Icon::Corners,
    Icon::Bubble,
    Icon::Shadow,
    Icon::Glow,
    Icon::Frame,
    Icon::Opacity,
    Icon::Drop,
    Icon::Flourish,
    Icon::InitialCap,
    Icon::Number,
    Icon::Signature,
    Icon::Border,
    Icon::Replace,
    Icon::Crop,
    Icon::Eye,
    Icon::Line,
    Icon::Rectangle,
    Icon::Oval,
    Icon::Star,
    Icon::Heart,
    Icon::Shapes,
    Icon::Group,
    Icon::Ungroup,
    Icon::Book,
    Icon::Bell,
    Icon::Calendar,
    Icon::Download,
    Icon::PageSetup,
    Icon::Font,
    Icon::NewTab,
    Icon::Palette,
    Icon::Menu,
    Icon::Lock,
    Icon::Unlock,
    Icon::Pin,
    Icon::ChevronLeft,
    Icon::ChevronRight,
    Icon::Eyedropper,
    Icon::Bandage,
    Icon::TurnLeft,
    Icon::TurnRight,
    Icon::Check,
    Icon::More,
    Icon::Lasso,
    Icon::RemoveBg,
    Icon::Resize,
    Icon::Portrait,
    Icon::Landscape,
    Icon::Bug,
    Icon::Bulb,
    Icon::Share,
    Icon::Ruler,
    Icon::Elements,
    Icon::Grid,
    Icon::Table,
    Icon::Gradient,
    Icon::LineSpacing,
    Icon::Arrow,
    Icon::Lightning,
    Icon::Trash,
    Icon::FlipH,
    Icon::FlipV,
    Icon::AddPage,
    Icon::Duplicate,
    Icon::SelectAll,
    Icon::Device,
    Icon::Guides,
    Icon::Solid,
];

/// One piece of a drawing, in grid units (0–24).
enum Part {
    /// An outline in a small path language: M L H V Q C Z, absolute only.
    Line(&'static str),
    /// A circle outline: center and radius.
    Ring(f32, f32, f32),
    /// A filled dot: center and radius.
    Dot(f32, f32, f32),
    /// A rounded rectangle outline: left, top, width, height, corner.
    Box(f32, f32, f32, f32, f32),
}

use Part::*;

/// The line width, in grid units.
const WEIGHT: f32 = 1.8;

/// What to draw, and whether to mirror it left to right.
fn drawing(icon: Icon) -> (Vec<Part>, bool) {
    let page = "M7 3 H14 L19 8 V19 Q19 21 17 21 H7 Q5 21 5 19 V5 Q5 3 7 3 Z";
    let fold = "M14 3 V7 Q14 8 15 8 H19";
    let parts = match icon {
        Icon::New => vec![Line(page), Line(fold), Line("M12 11.5 V17.5 M9 14.5 H15")],
        Icon::Open => vec![Line("M3 7 Q3 5 5 5 H9 L11 7 H19 Q21 7 21 9 V17 Q21 19 19 19 H5 Q3 19 3 17 Z"), Line("M3 10 H21")],
        Icon::Save => vec![Line("M5 3 H16 L21 8 V19 Q21 21 19 21 H5 Q3 21 3 19 V5 Q3 3 5 3 Z"), Line("M7.5 3 V7.5 H14.5 V3"), Line("M7 21 V14.5 Q7 13.5 8 13.5 H16 Q17 13.5 17 14.5 V21")],
        Icon::Print => vec![
            Line("M7 9 V4 Q7 3 8 3 H16 Q17 3 17 4 V9"),
            Line("M7 17.5 H5 Q3 17.5 3 15.5 V11 Q3 9 5 9 H19 Q21 9 21 11 V15.5 Q21 17.5 19 17.5 H17"),
            Box(7.0, 14.0, 10.0, 7.0, 1.0),
            Dot(17.5, 12.0, 0.9),
        ],
        Icon::Preview => vec![Line("M12 21 H7 Q5 21 5 19 V5 Q5 3 7 3 H14 L19 8 V10"), Line(fold), Ring(15.5, 15.5, 3.5), Line("M18 18 L21 21")],
        Icon::Cut => vec![Ring(6.5, 17.5, 3.0), Ring(17.5, 17.5, 3.0), Line("M8.6 15.4 L18 3.5"), Line("M15.4 15.4 L6 3.5")],
        Icon::Copy => vec![Box(9.0, 9.0, 12.0, 12.0, 2.0), Line("M5 15 Q3 15 3 13 V5 Q3 3 5 3 H13 Q15 3 15 5")],
        Icon::Paste => vec![Line("M9 4.5 H7 Q5 4.5 5 6.5 V19 Q5 21 7 21 H17 Q19 21 19 19 V6.5 Q19 4.5 17 4.5 H15"), Box(9.0, 2.5, 6.0, 4.0, 1.0), Line("M9 12 H15 M9 16 H13")],
        Icon::Undo | Icon::Redo => vec![Line("M9 14 L4 9 L9 4"), Line("M4 9 H14.5 Q20 9 20 14.5 Q20 20 14.5 20 H11")],
        Icon::FillColor => vec![Line("M11 3.5 L19 11.5 L12 18.5 Q11 19.5 10 18.5 L4 12.5 Q3 11.5 4 10.5 Z"), Line("M3.6 11.5 H18.5"), Line("M20.5 15 Q22.5 18 20.5 19.5 Q18.5 18 20.5 15 Z")],
        Icon::LineColor => vec![Line("M4 20 L20 4"), Dot(4.0, 20.0, 2.0), Dot(20.0, 4.0, 2.0)],
        Icon::Help => vec![Ring(12.0, 12.0, 9.0), Line("M9.5 9.5 Q9.5 7 12 7 Q14.5 7 14.5 9.5 Q14.5 11.2 12 12.2 V13.5"), Dot(12.0, 16.8, 1.1)],
        Icon::Sun => vec![
            Ring(12.0, 12.0, 4.0),
            Line("M12 2.5 V4.5 M12 19.5 V21.5 M2.5 12 H4.5 M19.5 12 H21.5 M5.3 5.3 L6.7 6.7 M17.3 17.3 L18.7 18.7 M5.3 18.7 L6.7 17.3 M17.3 6.7 L18.7 5.3"),
        ],
        Icon::Moon => vec![Line("M20 14.5 Q18.5 15.3 16.5 15.3 Q8.7 15.3 8.7 7.5 Q8.7 5.5 9.5 4 Q4 5.8 4 12 Q4 20 12 20 Q17.8 20 20 14.5 Z")],
        Icon::Sparkle => vec![Line("M11 4 Q12 10.5 18 12 Q12 13.5 11 20 Q10 13.5 4 12 Q10 10.5 11 4 Z"), Line("M19 2.5 V6.5 M17 4.5 H21")],
        Icon::Picture => vec![Box(3.0, 4.0, 18.0, 16.0, 2.0), Ring(8.5, 9.5, 1.8), Line("M3 17 L8.5 12 L13 16 L16 13.5 L21 18")],
        Icon::Letter => vec![Line("M5 7 V4.5 H19 V7"), Line("M12 4.5 V19.5"), Line("M9 19.5 H15")],
        Icon::Wand => vec![Line("M3.5 20.5 L14 10"), Line("M12.5 8.5 L15.5 11.5"), Line("M17 3 V6 M15.5 4.5 H18.5"), Line("M20 9.5 V11.5 M19 10.5 H21"), Line("M10 3 V5 M9 4 H11")],
        Icon::Seal => vec![Ring(12.0, 9.0, 6.0), Ring(12.0, 9.0, 2.5), Line("M8.5 13.8 L7 21 L12 18.5 L17 21 L15.5 13.8")],
        Icon::Camera => vec![Line("M5 8 Q3 8 3 10 V18 Q3 20 5 20 H19 Q21 20 21 18 V10 Q21 8 19 8 H16.5 L15 5 H9 L7.5 8 Z"), Ring(12.0, 13.5, 3.5)],
        Icon::Pencil => vec![Line("M15 4 L20 9 L9 20 H4 V15 Z"), Line("M12.5 6.5 L17.5 11.5")],
        Icon::Contacts => vec![Ring(12.0, 8.0, 4.0), Line("M4.5 20.5 Q4.5 14 12 14 Q19.5 14 19.5 20.5")],
        Icon::Flag => vec![Line("M5 21.5 V4"), Line("M5 4.5 Q8 2.8 11.5 4.5 Q15 6.2 19 4.5 V13.5 Q15 15.2 11.5 13.5 Q8 11.8 5 13.5")],
        Icon::Cloud => vec![Line("M7 19 Q2.5 19 2.5 14.8 Q2.5 10.8 6.6 10.4 Q7.6 5 12.5 5 Q17.4 5 18.1 10.4 Q21.5 11 21.5 14.8 Q21.5 19 17 19 Z")],
        Icon::ZoomIn => vec![Ring(10.5, 10.5, 6.5), Line("M15.3 15.3 L21 21"), Line("M7.5 10.5 H13.5 M10.5 7.5 V13.5")],
        Icon::ZoomOut => vec![Ring(10.5, 10.5, 6.5), Line("M15.3 15.3 L21 21"), Line("M7.5 10.5 H13.5")],
        Icon::AlignLeft => vec![Line("M4 6 H20 M4 10 H14 M4 14 H20 M4 18 H14")],
        Icon::AlignCenter => vec![Line("M4 6 H20 M7 10 H17 M4 14 H20 M7 18 H17")],
        Icon::AlignRight => vec![Line("M4 6 H20 M10 10 H20 M4 14 H20 M10 18 H20")],
        Icon::AlignJustify => vec![Line("M4 6 H20 M4 10 H20 M4 14 H20 M4 18 H20")],
        Icon::LineSpacing => vec![Line("M5.5 4 V20 M3 6.5 L5.5 4 L8 6.5 M3 17.5 L5.5 20 L8 17.5"), Line("M12 6 H21 M12 12 H21 M12 18 H21")],
        Icon::AlignTop => vec![Line("M4 4 H20"), Box(9.0, 7.5, 6.0, 12.5, 1.5)],
        Icon::AlignMiddle => vec![Line("M4 12 H8 M16 12 H20"), Box(9.0, 5.0, 6.0, 14.0, 1.5)],
        Icon::AlignBottom => vec![Line("M4 20 H20"), Box(9.0, 4.0, 6.0, 12.5, 1.5)],
        Icon::Fit => vec![Line("M14 4 H20 V10 M20 4 L13.5 10.5"), Line("M10 20 H4 V14 M4 20 L10.5 13.5")],
        Icon::Minimize => vec![Line("M6 12 H18")],
        Icon::Maximize => vec![Box(6.0, 6.0, 12.0, 12.0, 1.5)],
        Icon::Close => vec![Line("M6.5 6.5 L17.5 17.5 M17.5 6.5 L6.5 17.5")],
        Icon::ChevronDown => vec![Line("M6.5 9.5 L12 15 L17.5 9.5")],
        Icon::ChevronUp => vec![Line("M6.5 14.5 L12 9 L17.5 14.5")],
        Icon::Plus => vec![Line("M12 5.5 V18.5 M5.5 12 H18.5")],
        Icon::Minus => vec![Line("M5.5 12 H18.5")],
        Icon::Search => vec![Ring(10.5, 10.5, 6.5), Line("M15.3 15.3 L20 20")],
        Icon::TextBox => vec![Box(3.0, 4.0, 18.0, 16.0, 2.0), Line("M8.5 9 H15.5 M12 9 V16")],
        Icon::TextCircle => vec![Ring(12.0, 12.0, 9.0), Line("M8.5 9 H15.5 M12 9 V16")],
        Icon::Envelope => vec![Box(3.0, 5.0, 18.0, 14.0, 2.0), Line("M3.8 6.8 L12 13 L20.2 6.8")],
        Icon::Arc => vec![Line("M4 16 Q12 4 20 16")],
        Icon::Corners => vec![Line("M4 9 V4 H9 M15 4 H20 V9 M20 15 V20 H15 M9 20 H4 V15")],
        Icon::Bubble => vec![Line("M5 4 H19 Q21 4 21 6 V14 Q21 16 19 16 H11 L6.5 20 V16 H5 Q3 16 3 14 V6 Q3 4 5 4 Z")],
        Icon::Shadow => vec![Box(3.0, 3.0, 13.0, 13.0, 2.0), Line("M19.5 7.5 V18.5 Q19.5 20.5 17.5 20.5 H7.5")],
        Icon::Glow => vec![Ring(12.0, 12.0, 4.0), Ring(12.0, 12.0, 8.5)],
        Icon::Frame => vec![Box(3.0, 3.0, 18.0, 18.0, 1.5), Box(7.0, 7.0, 10.0, 10.0, 0.5), Line("M3.5 3.5 L7 7 M20.5 3.5 L17 7 M3.5 20.5 L7 17 M20.5 20.5 L17 17")],
        Icon::Opacity => vec![Ring(12.0, 12.0, 9.0), Line("M12 3 V21 M12 7.5 H19.5 M12 12 H21 M12 16.5 H19.5")],
        Icon::Drop => vec![Line("M12 3 Q19 11 19 15 Q19 21 12 21 Q5 21 5 15 Q5 11 12 3 Z")],
        Icon::Flourish => vec![Line("M3 12 Q7.5 5 12 12 Q16.5 19 21 12")],
        Icon::InitialCap => vec![Box(3.0, 3.0, 10.0, 10.0, 1.5), Line("M16.5 5 H21 M16.5 10 H21 M3 16 H21 M3 20.5 H15")],
        Icon::Number => vec![Line("M10 4 L8 20 M16.5 4 L14.5 20 M5 9 H20 M4 15 H19")],
        Icon::Signature => vec![Line("M3 16 Q6 5 8 10.5 Q10 16 12 11.5 Q14 7 15 12.5 Q16 16.5 21 13"), Line("M3 20.5 H21")],
        Icon::Border => vec![Box(3.0, 3.0, 18.0, 18.0, 2.0), Box(6.5, 6.5, 11.0, 11.0, 1.0)],
        Icon::Replace => vec![Line("M4.5 10 Q6 4.5 12 4.5 Q16 4.5 18.5 7.5 M19 3.5 V7.5 H15"), Line("M19.5 14 Q18 19.5 12 19.5 Q8 19.5 5.5 16.5 M5 20.5 V16.5 H9")],
        Icon::Crop => vec![Line("M6.5 2.5 V17.5 H21.5"), Line("M2.5 6.5 H17.5 V21.5")],
        Icon::Eye => vec![Line("M2.5 12 Q12 3 21.5 12 Q12 21 2.5 12 Z"), Ring(12.0, 12.0, 3.0)],
        Icon::Line => vec![Line("M4.5 19.5 L19.5 4.5")],
        Icon::Rectangle => vec![Box(3.0, 5.5, 18.0, 13.0, 2.0)],
        Icon::Oval => vec![Line("M12 5.5 C17 5.5 21 8.4 21 12 C21 15.6 17 18.5 12 18.5 C7 18.5 3 15.6 3 12 C3 8.4 7 5.5 12 5.5 Z")],
        Icon::Star => vec![Line("M12 3 L14.6 8.8 L21 9.4 L16.2 13.6 L17.6 20 L12 16.7 L6.4 20 L7.8 13.6 L3 9.4 L9.4 8.8 Z")],
        Icon::Heart => vec![Line("M12 20 Q3 14 3 8.5 Q3 4.5 7 4.5 Q10 4.5 12 7.5 Q14 4.5 17 4.5 Q21 4.5 21 8.5 Q21 14 12 20 Z")],
        Icon::Shapes => vec![Ring(7.5, 7.5, 4.0), Box(13.0, 13.0, 8.0, 8.0, 1.0), Line("M7.5 13.5 L11.5 20.5 H3.5 Z")],
        Icon::Group => vec![Box(3.0, 3.0, 11.0, 11.0, 2.0), Box(10.0, 10.0, 11.0, 11.0, 2.0)],
        Icon::Ungroup => vec![Box(3.0, 3.0, 8.5, 8.5, 2.0), Box(12.5, 12.5, 8.5, 8.5, 2.0)],
        Icon::Book => vec![Line("M5 18 V5 Q5 3.5 6.5 3.5 H19 V17 H7 Q5 17 5 19 Q5 20.5 7 20.5 H19 V17"), Ring(12.0, 9.0, 2.2)],
        Icon::Bell => vec![Line("M6 16 V11 Q6 5 12 5 Q18 5 18 11 V16 L19.5 18 H4.5 Z"), Line("M10 21 H14 M12 3 V5")],
        Icon::Calendar => vec![Box(3.0, 5.0, 18.0, 16.0, 2.0), Line("M3 10 H21 M8 3 V7 M16 3 V7")],
        Icon::Download => vec![Line("M12 3.5 V15 M7 10 L12 15 L17 10"), Line("M4 16.5 V18.5 Q4 20.5 6 20.5 H18 Q20 20.5 20 18.5 V16.5")],
        Icon::PageSetup => vec![Line(page), Line(fold), Line("M8.5 12.5 H15.5 M8.5 16.5 H13")],
        Icon::Font => vec![Line("M3 19 L8 6 L13 19 M4.8 14.5 H11.2"), Line("M15.5 11.5 Q16 10 18 10 Q20.5 10 20.5 12.5 V19 M20.5 15 Q15.5 14.5 15.5 17 Q15.5 19 17.8 19 Q20.5 19 20.5 16.5")],
        Icon::NewTab => vec![Box(3.0, 5.0, 18.0, 14.0, 2.0), Line("M3 9 H21"), Line("M12 11.5 V16.5 M9.5 14 H14.5")],
        Icon::Palette => vec![Line("M12 3 Q21 3 21 11 Q21 15 17.5 15 H15.5 Q13.5 15 13.5 17 Q13.5 18 14 19 Q14.5 21 12 21 Q3 21 3 12 Q3 3 12 3 Z"), Dot(8.0, 10.5, 1.3), Dot(12.0, 7.5, 1.3), Dot(16.0, 10.0, 1.3)],
        Icon::Menu => vec![Line("M4 6.5 H20 M4 12 H20 M4 17.5 H20")],
        Icon::Lock => vec![Box(5.0, 10.5, 14.0, 10.0, 2.0), Line("M8 10.5 V7.5 Q8 3.5 12 3.5 Q16 3.5 16 7.5 V10.5")],
        Icon::Unlock => vec![Box(5.0, 10.5, 14.0, 10.0, 2.0), Line("M8 10.5 V7.5 Q8 3.5 12 3.5 Q15.5 3.5 15.9 6.5")],
        Icon::Pin => vec![Line("M9 3.5 H15 M10 3.5 V9 L7 13.5 H17 L14 9 V3.5 M12 13.5 V20.5")],
        Icon::ChevronLeft => vec![Line("M14.5 6.5 L9 12 L14.5 17.5")],
        Icon::ChevronRight => vec![Line("M9.5 6.5 L15 12 L9.5 17.5")],
        Icon::Eyedropper => vec![Line("M13.5 8.5 L16 6 Q17.8 4.2 19.3 5.7 Q20.8 7.2 19 9 L16.5 11.5"), Line("M11.5 7.5 L17.5 13.5"), Line("M13.2 10.2 L6 17.4 L5 20 L7.6 19 L14.8 11.8")],
        Icon::Bandage => vec![Line("M14.53 4.53 C17.83 1.23 22.77 6.17 19.47 9.47 L9.47 19.47 C6.17 22.77 1.23 17.83 4.53 14.53 Z"), Line("M11.3 7.76 L16.24 12.7 M7.76 11.3 L12.7 16.24"), Dot(11.0, 12.0, 0.75), Dot(13.0, 12.0, 0.75), Dot(12.0, 11.0, 0.75), Dot(12.0, 13.0, 0.75)],
        Icon::TurnLeft | Icon::TurnRight => vec![Line("M6 7.8 Q8.5 4.5 12.5 4.5 Q19.5 4.5 19.5 12 Q19.5 19.5 12 19.5 Q6.5 19.5 4.9 14.5"), Line("M5.5 3.5 V8 H10")],
        Icon::Check => vec![Line("M4.5 12.5 L9.5 17.5 L19.5 6.5")],
        Icon::More => vec![Dot(5.5, 12.0, 1.7), Dot(12.0, 12.0, 1.7), Dot(18.5, 12.0, 1.7)],
        Icon::Lasso => vec![Line("M12 3.5 Q20.5 3.5 20.5 8.8 Q20.5 14 12 14 Q3.5 14 3.5 8.8 Q3.5 3.5 12 3.5 Z"), Line("M7.5 13 Q5.5 16 8 17.5 Q10 18.8 8.5 21.5")],
        Icon::RemoveBg => vec![Line("M3 7.5 V3 H7.5 M16.5 3 H21 V7.5 M21 16.5 V21 H16.5 M7.5 21 H3 V16.5"), Ring(12.0, 9.5, 3.2), Line("M6.8 18.5 Q7.5 14.8 12 14.8 Q16.5 14.8 17.2 18.5")],
        Icon::Resize => vec![Line("M3.5 12 H20.5"), Line("M7.5 8 L3.5 12 L7.5 16"), Line("M16.5 8 L20.5 12 L16.5 16")],
        Icon::Portrait => vec![Box(6.0, 3.0, 12.0, 18.0, 2.0)],
        Icon::Landscape => vec![Box(3.0, 6.0, 18.0, 12.0, 2.0)],
        Icon::Bug => vec![Line("M12 8.5 Q17 8.5 17 14.2 Q17 20 12 20 Q7 20 7 14.2 Q7 8.5 12 8.5 Z"), Line("M9.3 8.9 Q9.3 5 12 5 Q14.7 5 14.7 8.9"), Line("M12 11.5 V20 M7 13 H3.5 M17 13 H20.5 M7.4 17 L4.5 19 M16.6 17 L19.5 19 M8.3 9.5 L5.5 7 M15.7 9.5 L18.5 7")],
        Icon::Bulb => vec![Line("M9 17 Q9 14.8 7.4 13.3 Q5.5 11.5 5.5 9 Q5.5 3 12 3 Q18.5 3 18.5 9 Q18.5 11.5 16.6 13.3 Q15 14.8 15 17 Z"), Line("M9.5 20.5 H14.5")],
        Icon::Ruler => vec![Box(2.5, 7.5, 19.0, 9.0, 2.0), Line("M6.5 7.5 V11 M10.2 7.5 V13 M13.8 7.5 V11 M17.5 7.5 V13")],
        Icon::Share => vec![Ring(17.5, 5.5, 2.8), Ring(6.5, 12.0, 2.8), Ring(17.5, 18.5, 2.8), Line("M8.9 10.6 L15.1 6.9 M8.9 13.4 L15.1 17.1")],
        Icon::Elements => vec![Box(3.5, 3.5, 7.5, 7.5, 1.0), Line("M17 3.5 L21 10.5 H13 Z"), Ring(7.25, 16.75, 3.75), Ring(17.0, 17.0, 3.75)],
        Icon::Table => vec![Box(3.5, 5.0, 17.0, 14.0, 2.0), Line("M3.5 9.7 H20.5 M3.5 14.3 H20.5 M9.2 9.7 V19 M14.8 9.7 V19")],
        Icon::Gradient => vec![Box(3.5, 3.5, 17.0, 17.0, 2.5), Dot(7.8, 8.0, 1.8), Dot(7.8, 12.0, 1.8), Dot(7.8, 16.0, 1.8), Dot(12.2, 8.0, 1.2), Dot(12.2, 12.0, 1.2), Dot(12.2, 16.0, 1.2), Dot(16.3, 8.0, 0.7), Dot(16.3, 12.0, 0.7), Dot(16.3, 16.0, 0.7)],
        Icon::Grid => vec![Box(3.5, 3.5, 7.0, 7.0, 1.5), Box(13.5, 3.5, 7.0, 7.0, 1.5), Box(3.5, 13.5, 7.0, 7.0, 1.5), Box(13.5, 13.5, 7.0, 7.0, 1.5)],
        Icon::Arrow => vec![Line("M3.5 9 H13 V4.5 L20.5 12 L13 19.5 V15 H3.5 Z")],
        Icon::FlipH => vec![Line("M9 6 V18 H2.5 Z"), Line("M15 6 V18 H21.5 Z"), Line("M12 3 V6 M12 9 V11 M12 14 V16 M12 19 V21")],
        Icon::FlipV => vec![Line("M6 9 H18 V2.5 Z"), Line("M6 15 H18 V21.5 Z"), Line("M3 12 H6 M9 12 H11 M14 12 H16 M19 12 H21")],
        Icon::AddPage => vec![Box(8.0, 3.0, 12.5, 15.0, 2.0), Line("M4 7.5 V18.5 Q4 21 6.5 21 H15.5"), Line("M14.25 7.5 V13.5 M11.25 10.5 H17.25")],
        Icon::Duplicate => vec![Box(9.0, 9.0, 12.0, 12.0, 2.0), Line("M5 15 Q3 15 3 13 V5 Q3 3 5 3 H13 Q15 3 15 5"), Line("M15 12 V18 M12 15 H18")],
        Icon::SelectAll => vec![Line("M3 7 V5 Q3 3 5 3 H7 M10.5 3 H13.5 M17 3 H19 Q21 3 21 5 V7 M21 10.5 V13.5 M21 17 V19 Q21 21 19 21 H17 M13.5 21 H10.5 M7 21 H5 Q3 21 3 19 V17 M3 13.5 V10.5"), Line("M7.8 12.3 L10.8 15.3 L16.3 9")],
        Icon::Device => vec![Box(6.5, 2.5, 11.0, 19.0, 2.5), Line("M10.5 18.3 H13.5")],
        Icon::Guides => vec![Line("M7.5 3 V21 M3 16.5 H21"), Box(11.0, 5.5, 8.0, 7.5, 1.0)],
        Icon::Solid => vec![Dot(12.0, 12.0, 8.5)],
        Icon::Trash => vec![Line("M4 6.5 H20 M9 6.5 V4 H15 V6.5"), Line("M6 6.5 L7 20.5 H17 L18 6.5"), Line("M10 10.5 V16.5 M14 10.5 V16.5")],
        Icon::Lightning => vec![Line("M13.5 2.5 L5 13.5 H11.5 L10.5 21.5 L19 10.5 H12.5 Z")],
        Icon::Settings => vec![Line("M4 7 H6.6 M11.4 7 H20"), Ring(9.0, 7.0, 2.4), Line("M4 17 H12.6 M17.4 17 H20"), Ring(15.0, 17.0, 2.4)],
    };
    (parts, matches!(icon, Icon::Redo | Icon::TurnRight))
}

/// Adds a path written in the small path language to `pb`.
fn trace(pb: &mut tiny_skia::PathBuilder, d: &str) {
    // split "M7 3 H14" into commands and numbers
    let mut tokens: Vec<String> = Vec::new();
    for ch in d.chars() {
        if ch.is_ascii_alphabetic() {
            tokens.push(ch.to_string());
            tokens.push(String::new());
        } else if ch == ' ' || ch == ',' {
            tokens.push(String::new());
        } else if let Some(last) = tokens.last_mut() {
            last.push(ch);
        }
    }
    let mut cmd = 'M';
    let mut nums: Vec<f32> = Vec::new();
    let (mut x, mut y) = (0.0f32, 0.0f32);
    let flush = |cmd: char, nums: &mut Vec<f32>, pb: &mut tiny_skia::PathBuilder, x: &mut f32, y: &mut f32| {
        let need = match cmd {
            'M' | 'L' => 2,
            'H' | 'V' => 1,
            'Q' => 4,
            'C' => 6,
            _ => 0,
        };
        while need > 0 && nums.len() >= need {
            let n: Vec<f32> = nums.drain(..need).collect();
            match cmd {
                'M' => pb.move_to(n[0], n[1]),
                'L' => pb.line_to(n[0], n[1]),
                'H' => pb.line_to(n[0], *y),
                'V' => pb.line_to(*x, n[0]),
                'Q' => pb.quad_to(n[0], n[1], n[2], n[3]),
                _ => pb.cubic_to(n[0], n[1], n[2], n[3], n[4], n[5]),
            }
            match cmd {
                'H' => *x = n[0],
                'V' => *y = n[0],
                _ => (*x, *y) = (n[need - 2], n[need - 1]),
            }
        }
    };
    for t in tokens.into_iter().filter(|t| !t.is_empty()) {
        if let Some(c) = t.chars().next().filter(|c| c.is_ascii_alphabetic()) {
            flush(cmd, &mut nums, pb, &mut x, &mut y);
            cmd = c;
            if c == 'Z' {
                pb.close();
            }
        } else if let Ok(v) = t.parse() {
            nums.push(v);
        }
    }
    flush(cmd, &mut nums, pb, &mut x, &mut y);
}

/// The icon as white on clear, `px` pixels square.
fn render(icon: Icon, px: u32) -> egui::ColorImage {
    let px = px.max(8);
    let mut pixmap = tiny_skia::Pixmap::new(px, px).expect("icon size");
    let k = px as f32 / 24.0;
    let (parts, mirror) = drawing(icon);
    let at = if mirror { tiny_skia::Transform::from_row(-k, 0.0, 0.0, k, px as f32, 0.0) } else { tiny_skia::Transform::from_scale(k, k) };
    let mut paint = tiny_skia::Paint::default();
    paint.set_color_rgba8(255, 255, 255, 255);
    paint.anti_alias = true;
    let stroke = tiny_skia::Stroke { width: WEIGHT, line_cap: tiny_skia::LineCap::Round, line_join: tiny_skia::LineJoin::Round, ..Default::default() };
    for part in parts {
        let mut pb = tiny_skia::PathBuilder::new();
        let filled = match part {
            Line(d) => {
                trace(&mut pb, d);
                false
            }
            Ring(cx, cy, r) => {
                pb.push_circle(cx, cy, r);
                false
            }
            Dot(cx, cy, r) => {
                pb.push_circle(cx, cy, r);
                true
            }
            Box(l, t, w, h, c) => {
                let (r, b) = (l + w, t + h);
                pb.move_to(l + c, t);
                pb.line_to(r - c, t);
                pb.quad_to(r, t, r, t + c);
                pb.line_to(r, b - c);
                pb.quad_to(r, b, r - c, b);
                pb.line_to(l + c, b);
                pb.quad_to(l, b, l, b - c);
                pb.line_to(l, t + c);
                pb.quad_to(l, t, l + c, t);
                pb.close();
                false
            }
        };
        let Some(path) = pb.finish() else { continue };
        if filled {
            pixmap.fill_path(&path, &paint, tiny_skia::FillRule::Winding, at, None);
        } else {
            pixmap.stroke_path(&path, &paint, &stroke, at, None);
        }
    }
    egui::ColorImage::from_rgba_premultiplied([px as usize, px as usize], pixmap.data())
}

static MADE: Mutex<Option<HashMap<(Icon, u32), egui::TextureHandle>>> = Mutex::new(None);

/// Paints `icon` filling `rect`, in `ink`.
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, ink: Color32) {
    let ctx = painter.ctx();
    let px = (rect.width().max(rect.height()) * ctx.pixels_per_point()).round() as u32;
    let mut made = MADE.lock().unwrap();
    let tex = made.get_or_insert_with(HashMap::new).entry((icon, px)).or_insert_with(|| ctx.load_texture(format!("icon-{icon:?}-{px}"), render(icon, px), egui::TextureOptions::LINEAR)).id();
    let side = rect.width().min(rect.height());
    let square = Rect::from_center_size(rect.center(), egui::vec2(side, side));
    painter.image(tex, square, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), ink);
}

/// A toolbar icon button: a gray wash on hover, faded when unavailable.
pub fn button(ui: &mut egui::Ui, icon: Icon, tip: &str, enabled: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(36.0, 36.0), if enabled { egui::Sense::click() } else { egui::Sense::hover() });
    let v = ui.visuals();
    if enabled && resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(rect, 10.0, v.widgets.active.weak_bg_fill);
    } else if enabled && resp.hovered() {
        ui.painter().rect_filled(rect, 10.0, v.widgets.hovered.weak_bg_fill);
    }
    let ink = if enabled { v.text_color() } else { v.weak_text_color().gamma_multiply(0.6) };
    paint(ui.painter(), rect.shrink(8.0), icon, ink);
    resp.on_hover_text(tip)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_draws_something() {
        let all = ALL.iter().copied();
        for icon in all {
            let img = render(icon, 48);
            let inked = img.pixels.iter().filter(|p| p.a() > 128).count();
            assert!(inked > 20 && inked < 48 * 48 / 2, "{icon:?}: {inked} pixels");
        }
    }
}
