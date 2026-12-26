//! The window frame around the page: a title bar that also holds the menus
//! and window buttons, the two toolbars, the left tool panel, project and
//! page tabs, and the status bar.

use crate::table::Op;
use crate::fonts::Bold as _;
use eframe::egui::{self, Color32, Key, Modifiers, RichText, Sense, Stroke, vec2};

use crate::app::{Act, App};
use crate::colors::{self, Picked};
use crate::icons::{self, Icon};
use crate::model::*;
use crate::theme::{self, Look};

pub struct Section {
    pub title: &'static str,
    pub icon: Icon,
    pub tools: Vec<(&'static str, Act, &'static str)>,
}

pub fn sections() -> Vec<Section> {
    vec![
        Section {
            title: "New Project",
            icon: Icon::Sparkle,
            tools: vec![
                ("Start a New Project", Act::NewProject, "Pick what to make: a card, sign, banner, label and more"),
                ("New Tab", Act::NewTab, "Start another project in its own tab"),
                ("Open a Saved Project", Act::Open, "Open a PrintCraft design or an older project file"),
                ("Save This Project", Act::Save, "Save your work"),
            ],
        },
        Section {
            title: "Pictures",
            icon: Icon::Picture,
            tools: vec![
                ("Search Google Images", Act::Gallery(1), "Find photos and clip art with Google Images"),
                ("My Art", Act::MyArt, "Pictures you saved for reuse"),
                ("Insert Picture from File", Act::PictureFromFile, "Use a photo from your computer"),
                ("Create a Picture with AI", Act::AiPictures, "Describe a picture and have it drawn for you"),
                ("Save Picture to My Art", Act::SaveToMyArt, "Keep the selected picture for other projects"),
                ("Add Border...", Act::Borders, "Put a decorative border around the page"),
                ("Page Color & Pattern", Act::Backdrop, "Change the page's background color or pattern (backdrop)"),
                ("Page Gradient...", Act::PageGradient, "Blend two or more colors across the page's background"),
            ],
        },
        Section {
            title: "Text Tools",
            icon: Icon::Letter,
            tools: vec![
                ("Insert Text Box", Act::TextBox, "Add a box you can type in"),
                ("Insert Headline", Act::Headline, "Add a big decorative title"),
                ("Insert Text in a Shape", Act::TextInShape, "Text inside an oval, star, heart and more"),
                ("Insert Table...", Act::InsertTable, "Rows and columns to type in, for price lists, schedules and more"),
                ("Insert Address Merge Field", Act::AddressMerge, "Put an address from your address book"),
                ("Apply Text Shape", Act::TextShape, "Give the selected text box a shape; the words follow it"),
                ("Paragraph Settings", Act::Paragraph, "Line spacing, space between paragraphs, and indents"),
                ("Fit Text to Its Shape", Act::FitText, "Make the words grow or shrink to fill the box or shape"),
                ("Apply Speech Bubble", Act::SpeechBubble, "Turn the selected text into a speech bubble"),
            ],
        },
        Section {
            title: "Effects",
            icon: Icon::Wand,
            tools: vec![
                ("Apply Drop Shadow", Act::Shadow, "A shadow behind the selected item"),
                ("Apply Glow", Act::Glow, "A soft glow around the selected item"),
                ("Apply Frame", Act::Frame, "An outline around the selected item"),
                ("Apply Gradient", Act::Gradient, "Blend two or more colors across a shape, text box or headline"),
                ("See-Through 50%", Act::Opacity(0.5), "Make the selected item half see-through"),
                ("Solid Again", Act::Opacity(1.0), "Not see-through"),
                ("Tint 50%", Act::Tint(0.5), "Fade the colors toward white"),
                ("Tint 100%", Act::Tint(1.0), "Full color"),
            ],
        },
        Section {
            title: "Decorations",
            icon: Icon::Seal,
            tools: vec![
                ("Insert Seal", Act::Seal, "An award seal with your words"),
                ("Flourishes & Dividers...", Act::Ornaments, "Swirls, dividers, vines and underlines to dress up a page"),
                ("Insert Initial Capital", Act::InitialCap, "A large fancy first letter for a paragraph"),
                ("Insert Number", Act::Number, "A number in a circle"),
                ("Insert Signature...", Act::Signature, "Your name written in handwriting"),
                ("Borders...", Act::Borders, "Choose and adjust page borders"),
            ],
        },
        Section {
            title: "Photo Tools",
            icon: Icon::Camera,
            tools: vec![
                ("Replace Picture...", Act::ReplacePicture, "Swap the selected picture for another; it keeps its place, size and effects"),
                ("Crop & Orientation", Act::Photo(0), "Trim or turn the selected photo"),
                ("Adjust Color & Recolor", Act::Photo(1), "Richer, softer, warmer, or change its colors"),
                ("Adjust Brightness & Focus", Act::Photo(2), "Lighten, darken or sharpen"),
                ("Fix Red Eye", Act::Photo(3), "Remove red eye"),
                ("Touch Up Spots & Marks", Act::Photo(6), "Paint over a spot or a date stamp to remove it"),
                ("Apply Photo Effects", Act::Photo(4), "Black & white, sepia and more"),
                ("Cut Out & Remove Background", Act::Photo(5), "Shapes, custom outline, magic wand, background removal"),
            ],
        },
        Section {
            title: "Drawing Tools",
            icon: Icon::Pencil,
            tools: vec![
                ("Draw a Line", Act::Line, "A straight line"),
                ("Draw a Rectangle", Act::Shape(Outline::Rectangle), "A box"),
                ("Draw an Oval", Act::Shape(Outline::Ellipse), "An oval or circle"),
                ("Draw a Star", Act::Shape(Outline::Star), "A star"),
                ("Draw a Heart", Act::Shape(Outline::Heart), "A heart"),
                ("More Shapes...", Act::MoreShapes, "Pick from all 28 shapes"),
                ("Group", Act::Group, "Keep the selected items together"),
                ("Ungroup", Act::Ungroup, "Separate a group into its items"),
            ],
        },
        Section {
            title: "Addresses & Dates",
            icon: Icon::Contacts,
            tools: vec![
                ("Address Book", Act::AddressBook, "Names and addresses for envelopes and labels"),
                ("Event Reminder", Act::Reminders, "Birthdays coming up"),
                ("Calendar Maker", Act::CalendarMaker, "Fill a calendar with months, holidays and birthdays"),
                ("Insert an Address", Act::AddressMerge, "Put an address on the page"),
            ],
        },
        Section {
            title: "Print & Share",
            icon: Icon::Share,
            tools: vec![
                ("Print...", Act::Print, "Print your project"),
                ("Page Setup...", Act::PageSetup, "Paper size and direction"),
                ("Print Preview", Act::PrintPreview, "See exactly how it will print"),
                ("Save as PDF", Act::SavePdf, "Save a PDF to email or print elsewhere"),
                ("Save as Picture", Act::ExportPicture, "Save a PNG or JPEG picture"),
            ],
        },
        Section {
            title: "Online",
            icon: Icon::Cloud,
            tools: vec![
                ("Google Images", Act::Gallery(1), "Find photos and clip art with Google Images"),
                ("Online Fonts", Act::GetFonts, "Add free fonts"),
                ("AI Pictures", Act::AiPictures, "Make pictures from a description"),
            ],
        },
    ]
}

/// Everything the search box can find: (words, action, kind).
pub fn search_index() -> Vec<(String, Act, &'static str)> {
    let mut v: Vec<(String, Act, &'static str)> = Vec::new();
    for s in sections() {
        for (label, act, tip) in s.tools {
            v.push((format!("{label} — {tip}"), act, "Tool"));
        }
    }
    let more: [(&str, Act, &str); 41] = [
        ("Undo", Act::Undo, "Edit"),
        ("Redo", Act::Redo, "Edit"),
        ("Duplicate", Act::Duplicate, "Edit"),
        ("Select all", Act::SelectAll, "Edit"),
        ("Align left edges", Act::AlignItems(0), "Arrange"),
        ("Align centers", Act::AlignItems(1), "Arrange"),
        ("Align right edges", Act::AlignItems(2), "Arrange"),
        ("Align tops", Act::AlignItems(3), "Arrange"),
        ("Align middles", Act::AlignItems(4), "Arrange"),
        ("Align bottoms", Act::AlignItems(5), "Arrange"),
        ("Space evenly across", Act::Distribute(true), "Arrange"),
        ("Space evenly down", Act::Distribute(false), "Arrange"),
        ("Bring to front", Act::ToFront, "Arrange"),
        ("Send to back", Act::ToBack, "Arrange"),
        ("Flip horizontal mirror", Act::FlipH, "Arrange"),
        ("Rotate turn 90", Act::Rotate(90.0), "Arrange"),
        ("Lock unlock", Act::Lock, "Arrange"),
        ("Add a page panel", Act::AddPanel, "Pages"),
        ("Zoom fit to window", Act::Fit, "View"),
        ("Rulers show hide", Act::ToggleRulers, "View"),
        ("Dark mode light mode theme", Act::ToggleLook, "View"),
        ("Settings preferences options snapping printable area margins autosave interface modern classic", Act::Settings, "Settings"),
        ("Help topics how do I", Act::HelpTopics, "Help"),
        ("Keyboard shortcuts", Act::Help, "Help"),
        ("About PrintCraft", Act::About, "Help"),
        ("Export picture PNG JPEG", Act::ExportPicture, "File"),
        ("PDF", Act::SavePdf, "File"),
        ("Save as copy", Act::SaveAs, "File"),
        ("Fonts download", Act::GetFonts, "Online"),
        ("Eyedropper pick color from page", Act::PickColorFromPage(true), "Color"),
        ("Table look colors stripes heading", Act::TableLook, "Table"),
        ("Table add row above", Act::Table(Op::RowAbove), "Table"),
        ("Table add row below", Act::Table(Op::RowBelow), "Table"),
        ("Table add column left", Act::Table(Op::ColumnLeft), "Table"),
        ("Table add column right", Act::Table(Op::ColumnRight), "Table"),
        ("Table delete rows", Act::Table(Op::DeleteRows), "Table"),
        ("Table delete columns", Act::Table(Op::DeleteColumns), "Table"),
        ("Table merge cells", Act::Table(Op::Merge), "Table"),
        ("Table split cell", Act::Table(Op::Split), "Table"),
        ("Table make rows even", Act::Table(Op::EvenRows), "Table"),
        ("Table make columns even", Act::Table(Op::EvenColumns), "Table"),
    ];
    v.extend(more.into_iter().map(|(a, b, c)| (a.to_string(), b, c)));
    for (title, _) in crate::help::topics(false) {
        v.push((title.to_string(), Act::HelpTopics, "Help topic"));
    }
    v
}

fn item(ui: &mut egui::Ui, app: &mut App, label: &str, act: Act, out: &mut Option<Act>) {
    let on = app.enabled(&act);
    let mut r = ui.add_enabled(on, egui::Button::new(label));
    if let Some(why) = app.why_disabled(&act) {
        r = r.on_disabled_hover_text(why);
    }
    if r.clicked() {
        *out = Some(act);
        ui.close();
    }
}

pub(crate) fn menus(ui: &mut egui::Ui, app: &mut App, out: &mut Option<Act>) {
    ui.menu_button("File", |ui| {
        item(ui, app, "New...            Ctrl+N", Act::NewProject, out);
        item(ui, app, "New Tab           Ctrl+T", Act::NewTab, out);
        item(ui, app, "Open...           Ctrl+O", Act::Open, out);
        ui.separator();
        item(ui, app, "Save              Ctrl+S", Act::Save, out);
        item(ui, app, "Save As...", Act::SaveAs, out);
        item(ui, app, "Save as PDF...", Act::SavePdf, out);
        item(ui, app, "Export As Picture...", Act::ExportPicture, out);
        ui.separator();
        item(ui, app, "Page Setup...", Act::PageSetup, out);
        item(ui, app, "Print Preview", Act::PrintPreview, out);
        item(ui, app, "Print...          Ctrl+P", Act::Print, out);
        ui.separator();
        let recent = app.settings.recent.clone();
        ui.menu_button("Recent Projects", |ui| {
            if recent.is_empty() {
                ui.label("None yet");
            }
            for r in recent {
                let name = r.file_name().and_then(|s| s.to_str()).unwrap_or("?").to_string();
                if ui.button(name).clicked() {
                    app.open_path(r);
                    ui.close();
                }
            }
        });
        item(ui, app, "Close Tab         Ctrl+W", Act::CloseTab(app.active), out);
        item(ui, app, "Settings...", Act::Settings, out);
        item(ui, app, "Exit", Act::Exit, out);
    });
    ui.menu_button("Edit", |ui| {
        item(ui, app, "Undo              Ctrl+Z", Act::Undo, out);
        item(ui, app, "Redo              Ctrl+Y", Act::Redo, out);
        ui.separator();
        item(ui, app, "Cut               Ctrl+X", Act::Cut, out);
        item(ui, app, "Copy              Ctrl+C", Act::Copy, out);
        item(ui, app, "Paste             Ctrl+V", Act::Paste, out);
        item(ui, app, "Duplicate         Ctrl+D", Act::Duplicate, out);
        item(ui, app, "Select All        Ctrl+A", Act::SelectAll, out);
        item(ui, app, "Delete            Del", Act::Delete, out);
        ui.separator();
        item(ui, app, "Add a Page", Act::AddPanel, out);
        item(ui, app, "Project Notes...", Act::ProjectNotes, out);
    });
    ui.menu_button("View", |ui| {
        item(ui, app, "Zoom In           +", Act::ZoomIn, out);
        item(ui, app, "Zoom Out          -", Act::ZoomOut, out);
        item(ui, app, "Fit to Window     Ctrl+F", Act::Fit, out);
        ui.menu_button("Percent View", |ui| {
            for (l, z) in [("25%", 0.25), ("50%", 0.5), ("Actual Size", 1.0), ("200%", 2.0), ("400%", 4.0), ("600%", 6.0)] {
                item(ui, app, l, Act::Zoom(z), out);
            }
        });
        ui.separator();
        let rulers = if app.settings.show_rulers { "Hide Rulers" } else { "Show Rulers" };
        item(ui, app, rulers, Act::ToggleRulers, out);
        let guides = if app.settings.show_guides { "Hide Guidelines" } else { "Show Guidelines" };
        item(ui, app, guides, Act::ToggleGuides, out);
        item(ui, app, "Remove Guidelines on This Page", Act::ClearGuides, out);
        ui.separator();
        let pages = if app.settings.legacy_pages { "Show All Pages" } else { "One Page at a Time (Legacy Pages)" };
        item(ui, app, pages, Act::ToggleLegacyPages, out);
        if !app.settings.legacy_pages {
            let tile = if app.settings.tile_pages { "Pages in a List" } else { "Pages Side by Side" };
            item(ui, app, tile, Act::ToggleTilePages, out);
        }
        let look = if app.settings.look == Look::Light { "Dark Mode" } else { "Light Mode" };
        item(ui, app, look, Act::ToggleLook, out);
        ui.separator();
        for (i, p) in app.doc.panels.clone().iter().enumerate() {
            item(ui, app, &format!("{} Panel", p.name), Act::Panel(i), out);
        }
    });
    ui.menu_button("Insert", |ui| {
        item(ui, app, "From Google Images...", Act::Gallery(1), out);
        item(ui, app, "Flourish or Divider...", Act::Ornaments, out);
        item(ui, app, "From My Art...", Act::MyArt, out);
        if !crate::platform::WEB {
            item(ui, app, "From Content Packs...", Act::Gallery(0), out);
        }
        item(ui, app, "From File...", Act::PictureFromFile, out);
        item(ui, app, "AI Picture...", Act::AiPictures, out);
        ui.separator();
        item(ui, app, "Headline...", Act::Headline, out);
        item(ui, app, "Text Box", Act::TextBox, out);
        item(ui, app, "Text in a Shape", Act::TextInShape, out);
        item(ui, app, "Table...", Act::InsertTable, out);
        ui.separator();
        item(ui, app, "Border...", Act::Borders, out);
        item(ui, app, "Backdrop...", Act::Backdrop, out);
        item(ui, app, "Page Gradient...", Act::PageGradient, out);
        ui.menu_button("Custom Graphic", |ui| {
            item(ui, app, "Initial Capital", Act::InitialCap, out);
            item(ui, app, "Number", Act::Number, out);
            item(ui, app, "Seal", Act::Seal, out);
            item(ui, app, "Signature...", Act::Signature, out);
        });
        item(ui, app, "Line", Act::Line, out);
        item(ui, app, "Shape...", Act::MoreShapes, out);
        item(ui, app, "Page", Act::AddPanel, out);
    });
    ui.menu_button("Arrange", |ui| {
        ui.menu_button("Position", |ui| {
            item(ui, app, "Center on Page", Act::CenterPage, out);
            item(ui, app, "Center Horizontally", Act::CenterH, out);
            item(ui, app, "Center Vertically", Act::CenterV, out);
        });
        ui.menu_button("Align", |ui| {
            for (l, k) in [("Left Edges", 0), ("Centers", 1), ("Right Edges", 2), ("Tops", 3), ("Middles", 4), ("Bottoms", 5)] {
                item(ui, app, l, Act::AlignItems(k), out);
            }
            ui.separator();
            item(ui, app, "Space Evenly Across", Act::Distribute(true), out);
            item(ui, app, "Space Evenly Down", Act::Distribute(false), out);
        });
        ui.menu_button("Size", |ui| item(ui, app, "Size to Page", Act::FullPage, out));
        ui.menu_button("Rotate", |ui| {
            item(ui, app, "Left 90 degrees", Act::Rotate(-90.0), out);
            item(ui, app, "Right 90 degrees", Act::Rotate(90.0), out);
        });
        ui.menu_button("Flip", |ui| {
            item(ui, app, "Horizontal", Act::FlipH, out);
            item(ui, app, "Vertical", Act::FlipV, out);
        });
        ui.menu_button("Layer", |ui| {
            item(ui, app, "Bring Forward", Act::Forward, out);
            item(ui, app, "Bring to Front", Act::ToFront, out);
            item(ui, app, "Send Backward", Act::Backward, out);
            item(ui, app, "Send to Back", Act::ToBack, out);
        });
        item(ui, app, "Group             Ctrl+G", Act::Group, out);
        item(ui, app, "Ungroup           Ctrl+Shift+G", Act::Ungroup, out);
        item(ui, app, "Lock / Unlock", Act::Lock, out);
    });
    ui.menu_button("Effects", |ui| {
        item(ui, app, "Apply Drop Shadow...", Act::Shadow, out);
        item(ui, app, "Apply Glow...", Act::Glow, out);
        item(ui, app, "Apply Frame...", Act::Frame, out);
        item(ui, app, "Apply Gradient...", Act::Gradient, out);
        ui.menu_button("Tint", |ui| {
            for t in (1..=10).rev() {
                item(ui, app, &format!("{}%", t * 10), Act::Tint(t as f32 / 10.0), out);
            }
        });
        ui.menu_button("See-Through", |ui| {
            for t in (1..=10).rev() {
                item(ui, app, &format!("{}% solid", t * 10), Act::Opacity(t as f32 / 10.0), out);
            }
        });
        ui.separator();
        item(ui, app, "Crop & Orientation...", Act::Photo(0), out);
        item(ui, app, "Adjust Color & Recolor...", Act::Photo(1), out);
        item(ui, app, "Adjust Brightness & Focus...", Act::Photo(2), out);
        item(ui, app, "Fix Red Eye...", Act::Photo(3), out);
        item(ui, app, "Touch Up Spots & Marks...", Act::Photo(6), out);
        item(ui, app, "Apply Photo Effects...", Act::Photo(4), out);
        item(ui, app, "Cut Out & Remove Background...", Act::Photo(5), out);
    });
    ui.menu_button("Text", |ui| {
        item(ui, app, "Bold              Ctrl+B", Act::Bold, out);
        item(ui, app, "Italic            Ctrl+I", Act::Italic, out);
        item(ui, app, "Underline         Ctrl+U", Act::Underline, out);
        ui.menu_button("Horizontal Alignment", |ui| {
            item(ui, app, "Left", Act::Align(Align::Left), out);
            item(ui, app, "Center", Act::Align(Align::Center), out);
            item(ui, app, "Right", Act::Align(Align::Right), out);
            item(ui, app, "Full", Act::Align(Align::Justify), out);
        });
        ui.menu_button("Vertical Alignment", |ui| {
            item(ui, app, "Top", Act::VAlign(VAlign::Top), out);
            item(ui, app, "Middle", Act::VAlign(VAlign::Middle), out);
            item(ui, app, "Bottom", Act::VAlign(VAlign::Bottom), out);
        });
        ui.menu_button("Line Spacing", |ui| {
            for v in crate::paragraph::READY {
                item(ui, app, &crate::paragraph::label(v), Act::LineSpacing(v), out);
            }
        });
        item(ui, app, "Paragraph Settings...", Act::Paragraph, out);
        item(ui, app, "Text Box Shape...", Act::TextShape, out);
        item(ui, app, "Fit Text to Its Shape", Act::FitText, out);
        item(ui, app, "Apply Speech Bubble", Act::SpeechBubble, out);
        item(ui, app, "Stretch Headline Letters", Act::StretchText, out);
        item(ui, app, "Insert Address Merge Field...", Act::AddressMerge, out);
    });
    ui.menu_button("Table", |ui| {
        item(ui, app, "Insert Table...", Act::InsertTable, out);
        ui.separator();
        crate::table::menu(ui, app, out);
    });
    ui.menu_button("Tools", |ui| {
        item(ui, app, "Address Book...", Act::AddressBook, out);
        item(ui, app, "Event Reminder...", Act::Reminders, out);
        item(ui, app, "Calendar Maker...", Act::CalendarMaker, out);
        ui.separator();
        item(ui, app, "My Content Packs...", Act::ContentPacks, out);
        item(ui, app, "My Art...", Act::MyArt, out);
        item(ui, app, "Online Fonts...", Act::GetFonts, out);
        item(ui, app, "AI Pictures...", Act::AiPictures, out);
        ui.separator();
        item(ui, app, "Settings...", Act::Settings, out);
    });
    ui.menu_button("Window", |ui| {
        item(ui, app, "New Tab", Act::NewTab, out);
        let views = app.tab_views();
        for (i, (n, d)) in views.iter().enumerate() {
            item(ui, app, &format!("{}{}", if *d { "• " } else { "" }, n), Act::SwitchTab(i), out);
        }
        ui.separator();
        let look = if app.settings.look == Look::Light { "Switch to Dark Mode" } else { "Switch to Light Mode" };
        item(ui, app, look, Act::ToggleLook, out);
    });
    ui.menu_button("Help", |ui| {
        item(ui, app, "Help Topics...    F1", Act::HelpTopics, out);
        item(ui, app, "Getting Around", Act::Help, out);
        ui.separator();
        item(ui, app, "Report a Problem or Suggest an Idea...", Act::Report, out);
        if crate::update::wanted_here() {
            item(ui, app, "Check for Updates...", Act::CheckUpdates, out);
        }
        ui.separator();
        item(ui, app, "About PrintCraft...", Act::About, out);
    });
}

/// Title bar: app icon, menus, search, light/dark and window buttons.
/// Dragging empty space moves the window; double-click maximizes.
pub fn title_bar(ui: &mut egui::Ui, app: &mut App, icon: Option<&egui::TextureHandle>) -> Option<Act> {
    let mut out = None;
    let pal = theme::palette(app.settings.look);
    window_handle(ui);
    ui.horizontal(|ui| {
        ui.set_height(38.0);
        if let Some(t) = icon {
            ui.add_space(4.0);
            ui.add(egui::Image::new(t).fit_to_exact_size(vec2(26.0, 26.0)));
            ui.add_space(4.0);
        }
        // Menus take only the room they need.
        ui.scope(|ui| {
            ui.set_max_width(640.0);
            egui::MenuBar::new().ui(ui, |ui| menus(ui, app, &mut out));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            window_buttons(ui, &pal);
            let (icon_l, tip) = if app.settings.look == Look::Light { (Icon::Moon, "Switch to dark mode") } else { (Icon::Sun, "Switch to light mode") };
            if icons::button(ui, icon_l, tip, true).clicked() {
                out = Some(Act::ToggleLook);
            }
            ui.add_space(6.0);
            // It gets what the menus leave; the tool panel has one too.
            let room = ui.available_width() - 12.0;
            if room > 150.0 {
                search_box(ui, app, &mut out, room.min(380.0), "Search tools, settings, help");
            }
            // The project's name in whatever room is left.
            let free = ui.available_width().max(0.0);
            let (title_rect, _) = ui.allocate_exact_size(vec2(free, 30.0), Sense::hover());
            let galley = ui.painter().layout_no_wrap(app.title(), egui::FontId::proportional(13.0), pal.muted);
            if galley.size().x < title_rect.width() {
                ui.painter().galley(title_rect.center() - galley.size() / 2.0, galley, pal.muted);
            }
        });
    });
    out
}

/// The whole bar moves the window. Set up before the bar's menus and
/// buttons, so they still get their own clicks; anywhere else (the gap after
/// the menus included) picks up the window.
pub(crate) fn window_handle(ui: &egui::Ui) {
    let handle = ui.interact(ui.max_rect(), egui::Id::new("titlebar-move"), Sense::CLICK | Sense::DRAG); // not a Tab stop
    if handle.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    if handle.double_clicked() {
        let max = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
    }
}

/// Close, maximize and minimize, drawn right to left (none in a browser).
pub(crate) fn window_buttons(ui: &mut egui::Ui, pal: &theme::Palette) {
    // The browser version lives in a tab, so it has no window buttons.
    let buttons: &[(Icon, &str, i32)] = if crate::platform::WEB { &[] } else { &[(Icon::Close, "Close", 2), (Icon::Maximize, "Maximize", 1), (Icon::Minimize, "Minimize", 0)] };
    for &(glyph, tip, which) in buttons {
        let (r, resp) = ui.allocate_exact_size(vec2(46.0, 34.0), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(r, 8.0, if which == 2 { Color32::from_rgb(196, 43, 28) } else { ui.visuals().widgets.hovered.weak_bg_fill });
        }
        let ink = if which == 2 && resp.hovered() { Color32::WHITE } else { pal.text };
        icons::paint(ui.painter(), egui::Rect::from_center_size(r.center(), vec2(18.0, 18.0)), glyph, ink);
        if resp.on_hover_text(tip).clicked() {
            let ctx = ui.ctx().clone();
            match which {
                0 => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                1 => {
                    let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
                }
                _ => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            }
        }
    }
}

pub(crate) fn search_box(ui: &mut egui::Ui, app: &mut App, out: &mut Option<Act>, width: f32, hint: &str) {
    let id = egui::Id::new("search-text");
    let mut q: String = ui.ctx().data(|d| d.get_temp(id)).unwrap_or_default();
    let resp = crate::widgets::search(ui, &mut q, hint, width);
    if q.is_empty() && !resp.has_focus() {
        let key = if cfg!(target_os = "macos") { "⌘K" } else { "Ctrl K" };
        ui.painter().text(resp.rect.right_center() - vec2(16.0, 0.0), egui::Align2::RIGHT_CENTER, key, egui::FontId::proportional(12.5), ui.visuals().weak_text_color());
    }
    let wants = ui.ctx().input(|i| i.modifiers.command && i.key_pressed(Key::K));
    if wants {
        resp.request_focus();
    }
    let ql = q.to_lowercase();
    let words: Vec<&str> = ql.split_whitespace().collect();
    let hits: Vec<(String, Act, &str)> = if words.is_empty() {
        Vec::new()
    } else {
        search_index().into_iter().filter(|(t, _, _)| words.iter().all(|w| t.to_lowercase().contains(w))).take(12).collect()
    };
    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    if enter && let Some((label, act, kind)) = hits.first().cloned() {
        *out = Some(open_hit(app, act, kind, &label));
        q.clear();
    }
    if (resp.has_focus() || resp.lost_focus()) && !hits.is_empty() {
        egui::Area::new(egui::Id::new("search-results")).order(egui::Order::Foreground).fixed_pos(resp.rect.left_bottom() + vec2(0.0, 4.0)).show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(360.0);
                for (label, act, kind) in &hits {
                    let r = ui.add(egui::Button::new(format!("{label}   ·  {kind}")).frame(false).min_size(vec2(350.0, 22.0)));
                    if r.clicked() {
                        *out = Some(open_hit(app, act.clone(), kind, label));
                        q.clear();
                    }
                }
            });
        });
    }
    ui.ctx().data_mut(|d| d.insert_temp(id, q));
}

fn open_hit(app: &mut App, act: Act, kind: &str, label: &str) -> Act {
    if kind == "Help topic" {
        app.dialogs.push(crate::dialogs::Dialog::Help { query: label.to_string() });
        return Act::Zoom(app.zoom);
    }
    act
}

/// Row 1: file and editing buttons, colors, tint and see-through, help.
pub fn standard_bar(ui: &mut egui::Ui, app: &mut App) -> Option<Act> {
    let mut out = None;
    // A narrow window drops words first, then what the Edit menu has too.
    let room = ui.available_width();
    ui.horizontal(|ui| {
        let b = |ui: &mut egui::Ui, app: &App, out: &mut Option<Act>, icon, tip: &str, act: Act| {
            let tip = match app.why_disabled(&act) {
                Some(why) => format!("{tip}\n{why}"),
                None => tip.to_string(),
            };
            if icons::button(ui, icon, &tip, app.enabled(&act)).clicked() {
                *out = Some(act);
            }
        };
        b(ui, app, &mut out, Icon::New, "New project (Ctrl+N)", Act::NewProject);
        b(ui, app, &mut out, Icon::Open, "Open (Ctrl+O)", Act::Open);
        b(ui, app, &mut out, Icon::Save, "Save (Ctrl+S)", Act::Save);
        b(ui, app, &mut out, Icon::Preview, "Print preview", Act::PrintPreview);
        ui.separator();
        if room >= 820.0 {
            b(ui, app, &mut out, Icon::Cut, "Cut (Ctrl+X)", Act::Cut);
            b(ui, app, &mut out, Icon::Copy, "Copy (Ctrl+C)", Act::Copy);
            b(ui, app, &mut out, Icon::Paste, "Paste (Ctrl+V)", Act::Paste);
            ui.separator();
        }
        for (icon, label, tip, act) in [(Icon::Undo, "Undo", "Undo the last change (Ctrl+Z)", Act::Undo), (Icon::Redo, "Redo", "Redo (Ctrl+Y)", Act::Redo)] {
            if room < 1000.0 {
                b(ui, app, &mut out, icon, tip, act);
                continue;
            }
            let on = app.enabled(&act);
            let r = ui.add_enabled_ui(on, |ui| crate::widgets::icon_text_button(ui, icon, label)).inner.on_hover_text(tip);
            if r.clicked() {
                out = Some(act);
            }
        }
        ui.separator();
        color_button(ui, app, Ink::Fill);
        color_button(ui, app, Ink::Line);
        color_button(ui, app, Ink::Text);
        line_button(ui, app);
        tint_button(ui, app);
        // Settings, help and the one button that matters most, at the end.
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let print = Act::Print;
            if ui.add_enabled_ui(app.enabled(&print), |ui| crate::widgets::primary_icon(ui, Icon::Print, "Print")).inner.on_hover_text("Print (Ctrl+P)").clicked() {
                out = Some(print);
            }
            if crate::widgets::round_text_button(ui, "?").on_hover_text("Help (F1)").clicked() {
                out = Some(Act::HelpTopics);
            }
            let settings = if room < 900.0 { icons::button(ui, Icon::Settings, "Settings", true) } else { crate::widgets::icon_text_button(ui, Icon::Settings, "Settings") };
            if settings.on_hover_text("Settings").clicked() {
                out = Some(Act::Settings);
            }
        });
    });
    out
}

/// Which color a toolbar color button sets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ink {
    /// The inside of shapes, boxes and seals (a headline's second color).
    Fill,
    /// Outlines, lines and borders (a headline's edge).
    Line,
    /// Words.
    Text,
}

impl Ink {
    pub fn name(self) -> &'static str {
        match self {
            Ink::Fill => "Fill color",
            Ink::Line => "Line color",
            Ink::Text => "Text color",
        }
    }
    fn tip(self) -> &'static str {
        match self {
            Ink::Fill => "Fill color: the inside of shapes, boxes and seals",
            Ink::Line => "Line color: outlines, lines and borders",
            Ink::Text => "Text color: the words (or just the selected words)",
        }
    }
}

/// The color the button shows: the selected item's own color when there is
/// one, otherwise the color new things get.
pub fn shown_color(app: &App, ink: Ink) -> Rgba {
    let it = app.first_selected();
    match ink {
        Ink::Fill => match it.map(|i| (&i.content, i.fill)) {
            Some((Content::Headline { second, .. }, _)) => *second,
            Some((Content::Table(t), _)) => {
                let cell = app.cells_for(app.selected[0]).and_then(|c| c.first().copied()).unwrap_or(0);
                t.cells.get(cell).map_or(Rgba::NONE, |c| c.fill)
            }
            Some((_, f)) => f,
            None => app.fill_color,
        },
        Ink::Line => match it.map(|i| (&i.content, i.stroke)) {
            Some((Content::Headline { outline, .. }, _)) => *outline,
            Some((_, s)) => s,
            None => app.line_color,
        },
        Ink::Text => app.shown_look().map_or(app.text_color, |l| l.color),
    }
}

/// A color button: its icon with a bar of the color underneath (like a
/// word processor's text color button). The popup is the shared chooser.
pub fn color_button(ui: &mut egui::Ui, app: &mut App, ink: Ink) {
    let current = shown_color(app, ink);
    let (rect, resp) = ui.allocate_exact_size(vec2(34.0, 30.0), Sense::click());
    let v = ui.visuals().clone();
    if resp.hovered() {
        ui.painter().rect_filled(rect, 6.0, v.widgets.hovered.weak_bg_fill);
    }
    let icon_r = egui::Rect::from_center_size(rect.center_top() + vec2(0.0, 12.0), vec2(18.0, 18.0));
    match ink {
        Ink::Fill => icons::paint(ui.painter(), icon_r, Icon::FillColor, v.text_color()),
        Ink::Line => icons::paint(ui.painter(), icon_r, Icon::LineColor, v.text_color()),
        Ink::Text => {
            ui.painter().text(icon_r.center() + vec2(0.0, 1.0), egui::Align2::CENTER_CENTER, "A", egui::FontId::proportional(18.0), v.text_color());
        }
    }
    let bar = egui::Rect::from_min_max(egui::pos2(rect.left() + 5.0, rect.bottom() - 7.0), egui::pos2(rect.right() - 5.0, rect.bottom() - 2.0));
    let blend = if matches!(ink, Ink::Fill) { app.first_selected().and_then(|i| i.blend.clone()) } else { None };
    if let Some(g) = blend {
        crate::gradient::paint(ui.painter(), bar, &g);
    } else if current.is_clear() {
        ui.painter().rect_stroke(bar, 1.0, Stroke::new(1.0, v.weak_text_color()), egui::StrokeKind::Inside);
        ui.painter().line_segment([bar.left_bottom(), bar.right_top()], Stroke::new(1.0, Color32::RED));
    } else {
        // a fine edge, so black shows in dark mode and white in light
        let edge = theme::tones(app.settings.look).edge;
        ui.painter().rect_filled(bar, 2.0, colors::c32(current));
        ui.painter().rect_stroke(bar, 2.0, Stroke::new(1.0, edge), egui::StrokeKind::Outside);
    }
    let resp = resp.on_hover_text(ink.tip());
    egui::Popup::from_toggle_button_response(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        let key = match ink {
            Ink::Fill => "fill",
            Ink::Line => "line",
            Ink::Text => "text",
        };
        match colors::chooser(ui, key, ink.name(), current, &mut app.settings, true) {
            Some(Picked::Color(c, done)) => {
                apply_color(app, ink, c);
                if done {
                    ui.close();
                }
            }
            Some(Picked::Eyedropper) => {
                app.eyedropper = Some(ink as u8);
                ui.close();
            }
            None => {}
        }
        if matches!(ink, Ink::Fill) && app.enabled(&Act::Gradient) {
            ui.separator();
            if ui.button("Gradient...").on_hover_text("Blend two or more colors").clicked() {
                let ctx = ui.ctx().clone();
                app.run(Act::Gradient, &ctx);
                ui.close();
            }
        }
    });
}

/// Things a line thickness and style apply to.
pub fn has_line(it: &Item) -> bool {
    !matches!(it.content, Content::Headline { .. } | Content::Border { .. } | Content::Group { .. })
}

/// A small picture of a line style (white, tinted when drawn).
fn line_style_texture(app: &mut App, ctx: &egui::Context, style: u8) -> Option<egui::TextureHandle> {
    let key = format!("line-style-{style}");
    if !app.design_thumbs.contains_key(&key) {
        let mut pm = tiny_skia::Pixmap::new(132, 26)?;
        crate::raster::styled_stroke(&mut pm, &[(10.0, 13.0), (122.0, 13.0)], false, style, 2.5, tiny_skia::Color::WHITE);
        let tex = ctx.load_texture(&key, egui::ColorImage::from_rgba_premultiplied([132, 26], pm.data()), egui::TextureOptions::LINEAR);
        app.design_thumbs.insert(key.clone(), tex);
    }
    app.design_thumbs.get(&key).cloned()
}

/// Line thickness and style for the selected shapes and lines (or for new
/// ones when nothing is selected).
pub fn line_button(ui: &mut egui::Ui, app: &mut App) {
    let (rect, resp) = ui.allocate_exact_size(vec2(40.0, 30.0), Sense::click());
    let v = ui.visuals().clone();
    if resp.hovered() {
        ui.painter().rect_filled(rect, 6.0, v.widgets.hovered.weak_bg_fill);
    }
    for (k, wdt) in [0.8f32, 1.8, 3.4].iter().enumerate() {
        let y = rect.top() + 8.0 + k as f32 * 7.0;
        ui.painter().line_segment([egui::pos2(rect.left() + 7.0, y), egui::pos2(rect.right() - 7.0, y)], Stroke::new(*wdt, v.text_color()));
    }
    let resp = resp.on_hover_text("Line: thickness and style of outlines and lines (solid, dashed, dotted, double, wavy…)");
    egui::Popup::from_toggle_button_response(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| line_body(ui, app));
}

/// Thickness and style of lines.
pub fn line_body(ui: &mut egui::Ui, app: &mut App) {
    let sel: Vec<(f32, u8)> = app.page().items.iter().filter(|i| app.selected.contains(&i.id) && has_line(i)).map(|i| (i.stroke_pt, i.line_style)).collect();
    let (pt, style) = sel.first().copied().unwrap_or((app.line_pt, app.line_style));
    let v = ui.visuals().clone();
    ui.set_min_width(300.0);
    ui.label(RichText::new(if sel.is_empty() { "Line for new shapes and lines" } else { "Line" }).size(15.0));
    let mut new_pt = pt;
    let mut new_style = style;
    let mut step = false;
    ui.horizontal_wrapped(|ui| {
        for (name, p) in [("None", 0.0), ("Hairline", 0.25), ("Thin", 1.0), ("Medium", 2.0), ("Thick", 4.0), ("Heavy", 8.0)] {
            if ui.selectable_label((pt - p).abs() < 0.01, name).clicked() {
                new_pt = p;
                step = true;
            }
        }
    });
    let r = crate::widgets::slider(ui, &mut new_pt, 0.0..=24.0, |s| s.text("Thickness").suffix(" pt").fixed_decimals(2));
    if r.drag_started() || (r.changed() && !r.dragged()) {
        step = true;
    }
    ui.add_space(4.0);
    ui.label(RichText::new("Style").bold());
    egui::Grid::new("line-styles").spacing([6.0, 4.0]).show(ui, |ui| {
        for (i, name) in crate::raster::LINE_STYLES.iter().enumerate() {
            let tex = line_style_texture(app, ui.ctx(), i as u8);
            let (r, resp) = ui.allocate_exact_size(vec2(140.0, 44.0), Sense::click());
            let on = style == i as u8;
            ui.painter().rect_filled(r, 6.0, if on { v.selection.bg_fill.gamma_multiply(0.35) } else if resp.hovered() { v.widgets.hovered.weak_bg_fill } else { v.widgets.inactive.weak_bg_fill });
            if let Some(t) = tex {
                ui.painter().image(t.id(), egui::Rect::from_min_size(r.min + vec2(4.0, 3.0), vec2(132.0, 26.0)), egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), v.text_color());
            }
            ui.painter().text(r.center_bottom() - vec2(0.0, 3.0), egui::Align2::CENTER_BOTTOM, *name, egui::FontId::proportional(11.5), v.text_color());
            if resp.clicked() {
                new_style = i as u8;
                step = true;
            }
            if i % 2 == 1 {
                ui.end_row();
            }
        }
    });
    if (new_pt - pt).abs() > 1e-4 || new_style != style {
        if sel.is_empty() {
            (app.line_pt, app.line_style) = (new_pt, new_style);
        } else {
            if step {
                app.checkpoint();
            }
            let ids = app.selected.clone();
            let stroke = app.line_color;
            for it in app.page_mut().items.iter_mut().filter(|i| ids.contains(&i.id) && has_line(i)) {
                it.stroke_pt = new_pt;
                it.line_style = new_style;
                // A thickness on something with no line color yet makes it show.
                if new_pt > 0.0 && it.stroke.is_clear() {
                    it.stroke = stroke;
                }
            }
        }
    }
}

/// Tint (fade toward white) and see-through, as one toolbar button.
pub fn tint_button(ui: &mut egui::Ui, app: &mut App) {
    let (rect, resp) = ui.allocate_exact_size(vec2(68.0, 30.0), Sense::click());
    let v = ui.visuals().clone();
    if resp.hovered() {
        ui.painter().rect_filled(rect, 6.0, v.widgets.hovered.weak_bg_fill);
    }
    // A little checkerboard with a color fading across it, then the word "Fade".
    let sw = egui::Rect::from_min_size(rect.left_center() + vec2(5.0, -9.0), vec2(18.0, 18.0));
    for k in 0..9 {
        let (cx, cy) = ((k % 3) as f32, (k / 3) as f32);
        let cell = egui::Rect::from_min_size(sw.min + vec2(cx * 6.0, cy * 6.0), vec2(6.0, 6.0));
        ui.painter().rect_filled(cell, 0.0, if (k % 2) == 0 { Color32::from_gray(205) } else { Color32::WHITE });
    }
    for i in 0..6 {
        let t = i as f32 / 6.0;
        let seg = egui::Rect::from_min_size(egui::pos2(sw.left() + sw.width() * t, sw.top()), vec2(sw.width() / 6.0 + 0.3, sw.height()));
        ui.painter().rect_filled(seg, 0.0, Color32::from_rgb(58, 154, 217).gamma_multiply(1.0 - t));
    }
    ui.painter().rect_stroke(sw, 3.0, Stroke::new(1.0, v.weak_text_color()), egui::StrokeKind::Outside);
    ui.painter().text(sw.right_center() + vec2(7.0, 0.0), egui::Align2::LEFT_CENTER, "Fade", egui::FontId::proportional(14.0), v.text_color());
    let resp = resp.on_hover_text("Fade and see-through: lighten the selected item's colors, or let what's behind it show through");
    egui::Popup::from_toggle_button_response(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| tint_body(ui, app));
}

/// Fade and see-through.
pub fn tint_body(ui: &mut egui::Ui, app: &mut App) {
    let (tint, opacity) = app.first_selected().map(|i| (i.tint, i.opacity)).unwrap_or((1.0, 1.0));
    ui.set_min_width(260.0);
    if app.selected.is_empty() {
        ui.label("Select something on the page first.");
        return;
    }
    let mut t = tint * 100.0;
    let mut o = opacity * 100.0;
    ui.label("Fade (lightens the colors toward white)");
    let rt = crate::widgets::slider(ui, &mut t, 10.0..=100.0, |s| s.suffix("%").step_by(5.0));
    ui.label("Solid ↔ see-through");
    let ro = crate::widgets::slider(ui, &mut o, 5.0..=100.0, |s| s.suffix("% solid").step_by(5.0));
    if rt.drag_started() || ro.drag_started() || ((rt.changed() || ro.changed()) && !rt.dragged() && !ro.dragged()) {
        app.checkpoint();
    }
    if rt.changed() || ro.changed() {
        let ids = app.selected.clone();
        for it in app.page_mut().items.iter_mut().filter(|i| ids.contains(&i.id)) {
            it.tint = t / 100.0;
            it.opacity = o / 100.0;
        }
    }
}

pub fn apply_color(app: &mut App, ink: Ink, c: Rgba) {
    match ink {
        Ink::Fill => app.fill_color = c,
        Ink::Line => app.line_color = c,
        Ink::Text => {
            app.text_color = c;
            // Selected words only, when some are selected.
            if app.style_selection(&|s, _| s.color = Some(c)) {
                return;
            }
        }
    }
    if app.selected.is_empty() {
        return;
    }
    app.checkpoint();
    let ids = app.selected.clone();
    let cells = app.cells_for(ids[0]);
    for it in app.page_mut().items.iter_mut().filter(|i| ids.contains(&i.id)) {
        // A plain color takes the gradient's place.
        let letters = matches!(it.content, Content::Headline { .. });
        if matches!(ink, Ink::Fill) || (letters && matches!(ink, Ink::Text)) {
            it.blend = None;
        }
        if !matches!(ink, Ink::Line)
            && let Some(t) = it.table_mut()
        {
            for (_, cell) in t.cells.iter_mut().enumerate().filter(|(i, _)| cells.as_ref().is_none_or(|v| v.contains(i))) {
                if matches!(ink, Ink::Text) { cell.look.color = c } else { cell.fill = c }
            }
            continue;
        }
        match (&mut it.content, ink) {
            (Content::Headline { look, .. }, Ink::Text) => look.color = c,
            (Content::Headline { second, .. }, Ink::Fill) => *second = c,
            (Content::Headline { outline, .. }, Ink::Line) => *outline = c,
            (Content::Text { look, .. }, Ink::Text) => look.color = c,
            (_, Ink::Text) => {}
            (_, Ink::Fill) => it.fill = c,
            (_, Ink::Line) => {
                it.stroke = c;
                if it.stroke_pt <= 0.0 {
                    it.stroke_pt = 1.0;
                }
            }
        }
    }
}

/// Change the look of the text being edited or the selected text items.
pub fn change_look(app: &mut App, checkpoint: bool, f: &dyn Fn(&mut TextLook)) {
    if checkpoint {
        app.checkpoint();
    }
    let ids: Vec<u64> = app.editing.as_ref().map(|(id, _)| vec![*id]).unwrap_or_else(|| app.selected.clone());
    let cells = ids.first().and_then(|id| app.cells_for(*id));
    for it in app.page_mut().items.iter_mut().filter(|i| ids.contains(&i.id)) {
        it.each_look(cells.as_deref(), f);
    }
    for id in ids {
        app.fit_rows(id);
    }
}

/// "Preview" written in a font, for the font list.
pub fn font_sample(app: &mut App, ctx: &egui::Context, family: &str, budget: &mut usize) -> Option<egui::TextureHandle> {
    if let Some(t) = app.font_previews.get(family) {
        return t.clone();
    }
    if *budget == 0 {
        return None;
    }
    *budget -= 1;
    let bytes = app.fonts.face_bytes(family, false, false);
    let ink = Color32::WHITE; // tinted with the theme's text color when drawn
    let tex = crate::raster::text_image(&bytes, "Preview", 22.0, [ink.r(), ink.g(), ink.b()])
        .map(|(w, h, rgba)| ctx.load_texture(format!("fontprev-{family}"), egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba), egui::TextureOptions::LINEAR));
    app.font_previews.insert(family.to_string(), tex.clone());
    tex
}

/// Font list with previews. Arrow keys move through it and the text on
/// the page changes as you go; Enter or a click keeps the choice.
pub(crate) fn font_picker(ui: &mut egui::Ui, app: &mut App, current: &str, width: f32) {
    let resp = crate::widgets::field_button(ui, RichText::new(current).bold(), width).on_hover_text("Font (arrow keys try each one on your text)");
    let state = egui::Id::new("font-picker-open");
    let families = app.fonts.families();
    let mut budget = 6;
    egui::Popup::from_toggle_button_response(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_min_width(360.0);
        // One undo step for the whole browse.
        if !ui.ctx().data(|d| d.get_temp::<bool>(state).unwrap_or(false)) {
            ui.ctx().data_mut(|d| d.insert_temp(state, true));
            app.checkpoint();
        }
        let mut idx = families.iter().position(|f| f == current).unwrap_or(0);
        let (down, up, enter) = ui.input_mut(|i| (i.consume_key(Modifiers::NONE, Key::ArrowDown), i.consume_key(Modifiers::NONE, Key::ArrowUp), i.consume_key(Modifiers::NONE, Key::Enter)));
        let mut moved = false;
        if down && idx + 1 < families.len() {
            idx += 1;
            moved = true;
        }
        if up && idx > 0 {
            idx -= 1;
            moved = true;
        }
        if moved {
            let f = families[idx].clone();
            change_look(app, false, &|l| l.family = f.clone());
        }
        if enter {
            ui.close();
        }
        ui.label(RichText::new("↑ ↓ to try fonts on your text, Enter to keep").weak().size(12.0));
        egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            for (i, f) in families.iter().enumerate() {
                let tex = font_sample(app, ui.ctx(), f, &mut budget);
                let (r, row) = ui.allocate_exact_size(vec2(340.0, 30.0), Sense::click());
                let v = ui.visuals();
                if i == idx {
                    ui.painter().rect_filled(r, 4.0, v.selection.bg_fill.gamma_multiply(0.5));
                } else if row.hovered() {
                    ui.painter().rect_filled(r, 4.0, v.widgets.hovered.weak_bg_fill);
                }
                ui.painter().text(r.left_center() + vec2(8.0, 0.0), egui::Align2::LEFT_CENTER, f, egui::FontId::proportional(14.0), v.text_color());
                if let Some(t) = tex {
                    let s = t.size_vec2();
                    let k = 22.0 / s.y.max(1.0);
                    let img = egui::Rect::from_min_size(egui::pos2(r.right() - s.x * k - 8.0, r.center().y - 11.0), s * k);
                    ui.painter().image(t.id(), img, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), ui.visuals().text_color());
                }
                if i == idx && moved {
                    row.scroll_to_me(Some(egui::Align::Center));
                }
                if row.clicked() {
                    let f = f.clone();
                    change_look(app, false, &|l| l.family = f.clone());
                    ui.close();
                }
            }
            if app.fonts.scanning() {
                ui.label(RichText::new("Looking for more fonts…").weak());
            }
        });
        if budget == 0 {
            ui.ctx().request_repaint();
        }
    });
    if !egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp)) {
        ui.ctx().data_mut(|d| d.insert_temp(state, false));
    }
}

/// Change the size of the chosen words, or all of them.
pub fn set_size(app: &mut App, v: f32) -> f32 {
    let v = v.clamp(4.0, 400.0);
    if !app.style_selection(&|s, _| s.size = Some(v)) {
        change_look(app, true, &|l| l.size = v);
    }
    v
}

/// One box for font size: type a number, scroll on it, or pick from ▾.
pub(crate) fn size_box(ui: &mut egui::Ui, app: &mut App, size: f32) {
    let id = egui::Id::new("size-box");
    let mut text: String = ui.ctx().data(|d| d.get_temp::<(String, f32)>(id)).filter(|v| (v.1 - size).abs() < 0.01).map(|v| v.0).unwrap_or_else(|| format!("{}", (size * 10.0).round() / 10.0));
    let t = theme::tones(app.settings.look);
    let frame = egui::Frame::new().fill(t.field).corner_radius(12.0).stroke(Stroke::new(1.0, t.edge)).inner_margin(egui::Margin { left: 12, right: 4, top: 3, bottom: 3 });
    frame.show(ui, |ui| {
        ui.set_height(26.0);
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(34.0).vertical_align(egui::Align::Center).frame(egui::Frame::NONE)).on_hover_text("Font size in points: type, scroll, or pick ▾");
        let mut pick = None;
        if r.lost_focus()
            && let Ok(v) = text.trim().parse::<f32>()
        {
            pick = Some(v);
        }
        if r.hovered() {
            let s = ui.input(|i| i.smooth_scroll_delta.y);
            if s.abs() > 0.5 {
                pick = Some(size + s.signum());
            }
        }
        let (arrow_r, arrow) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
        let ink = if ui.is_enabled() { ui.visuals().text_color() } else { ui.visuals().weak_text_color() };
        if arrow.hovered() {
            ui.painter().rect_filled(arrow_r, 8.0, ui.visuals().widgets.hovered.weak_bg_fill);
        }
        icons::paint(ui.painter(), arrow_r.shrink(5.0), Icon::ChevronDown, ink);
        egui::Popup::from_toggle_button_response(&arrow).show(|ui| {
            for s in [8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 20.0, 24.0, 28.0, 36.0, 48.0, 60.0, 72.0, 96.0, 120.0] {
                if ui.selectable_label((s - size).abs() < 0.1, format!("{s}")).clicked() {
                    pick = Some(s);
                    ui.close();
                }
            }
        });
        if let Some(v) = pick {
            text = format!("{}", set_size(app, v));
        }
        ui.ctx().data_mut(|d| d.insert_temp(id, (text, size)));
        });
    });
}

const FIT_WORDS: &str = "Fit text to box";
/// How wide the first two of `paragraph_group` are.
const PARAGRAPH: [f32; 2] = [192.0, 116.0];

/// The last buttons of the text bar: 0 lines the words up left to right, 1
/// top to bottom, 2 makes them fit their box. `menus`: whether a button may
/// open a menu of its own.
fn paragraph_group(ui: &mut egui::Ui, app: &App, look: &crate::model::TextLook, which: usize, menus: bool) -> Option<Act> {
    use crate::widgets::{self as w, Face};
    let mut out = None;
    w::pill_group(ui, |ui| match which {
        0 => {
            for (a, icon, tip) in [(Align::Left, Icon::AlignLeft, "Align left"), (Align::Center, Icon::AlignCenter, "Center"), (Align::Right, Icon::AlignRight, "Align right"), (Align::Justify, Icon::AlignJustify, "Full justify")] {
                if w::icon_toggle(ui, icon, look.align == a, tip).clicked() {
                    out = Some(Act::Align(a));
                }
            }
            if !app.enabled(&Act::Paragraph) {
                ui.disable();
            }
            crate::paragraph::button(ui, app, menus, &mut out);
        }
        1 => {
            for (a, icon, tip) in [(VAlign::Top, Icon::AlignTop, "Top"), (VAlign::Middle, Icon::AlignMiddle, "Middle"), (VAlign::Bottom, Icon::AlignBottom, "Bottom")] {
                if w::icon_toggle(ui, icon, look.valign == a, tip).clicked() {
                    out = Some(Act::VAlign(a));
                }
            }
        }
        _ => {
            let fitting = matches!(app.first_selected().map(|i| &i.content), Some(Content::Text { fit: true, .. }));
            if !app.enabled(&Act::FitText) {
                ui.disable();
            }
            if w::toggle(ui, Face::Words(FIT_WORDS), fitting, "Make the words fill the box or shape").clicked() {
                out = Some(Act::FitText);
            }
        }
    });
    out
}

/// Row 2: text style, font, size, bold/italic/underline, alignment.
pub fn text_bar(ui: &mut egui::Ui, app: &mut App) -> Option<Act> {
    use crate::widgets::{self as w, Face};
    let mut out = None;
    let look = app.shown_look();
    let enabled = look.is_some();
    let look = look.unwrap_or_default();
    // What is selected, said at the end of the row.
    let picked = match app.selected.len() {
        0 => String::new(),
        1 => app.first_selected().map(|i| format!("{} selected", i.kind_name())).unwrap_or_default(),
        n => format!("{n} things selected"),
    };
    const STYLES: [(&str, f32, bool); 6] = [("Poster", 48.0, true), ("Heading", 28.0, true), ("Subhead", 20.0, true), ("Body Copy", 12.0, false), ("Small Copy", 9.0, false), ("Card", 16.0, false)];
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        w::context_chip(ui, Icon::Letter, theme::HUES[2], "Text", enabled).on_hover_text(if enabled { "These change the selected words" } else { "Select some words to change how they look" });
        ui.add_enabled_ui(enabled, |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            // the style whose size and weight match, if any
            let current = STYLES.iter().find(|(_, s, b)| (look.size - s).abs() < 0.1 && look.bold == *b).map(|(n, _, _)| *n).unwrap_or("Text Style");
            let mut style_pick: Option<(f32, bool)> = None;
            let resp = w::field_button(ui, RichText::new(current), 136.0).on_hover_text("Ready-made text sizes");
            egui::Popup::from_toggle_button_response(&resp).show(|ui| {
                ui.set_min_width(150.0);
                for (n, s, b) in STYLES {
                    if ui.selectable_label(n == current, n).clicked() {
                        style_pick = Some((s, b));
                        ui.close();
                    }
                }
            });
            if let Some((s, b)) = style_pick {
                change_look(app, true, &|l| {
                    l.size = s;
                    l.bold = b;
                });
            }
            font_picker(ui, app, &look.family, 190.0);
            size_box(ui, app, look.size);
            ui.add_space(4.0);
            w::pill_group(ui, |ui| {
                if w::toggle(ui, Face::Text(RichText::new("B").bold()), look.bold, "Bold (Ctrl+B)").clicked() {
                    out = Some(Act::Bold);
                }
                if w::toggle(ui, Face::Text(RichText::new("I").italics()), look.italic, "Italic (Ctrl+I)").clicked() {
                    out = Some(Act::Italic);
                }
                if w::toggle(ui, Face::Text(RichText::new("U").underline()), look.underline, "Underline (Ctrl+U)").clicked() {
                    out = Some(Act::Underline);
                }
            });
            // What there's no room for goes under a "..." button, last first.
            let gap = ui.spacing().item_spacing.x;
            let widths = [PARAGRAPH[0], PARAGRAPH[1], w::words_width(ui, FIT_WORDS) + 4.0];
            let room = ui.available_width() - 6.0;
            let fits = |n: usize, more: f32| widths[..n].iter().sum::<f32>() + gap * (n as f32 - 1.0).max(0.0) + more <= room;
            let shown = if fits(3, 0.0) { 3 } else { (0..3).rev().find(|n| fits(*n, 40.0 + gap)).unwrap_or(0) };
            for n in 0..shown {
                out = paragraph_group(ui, app, &look, n, true).or(out.take());
            }
            if shown < 3 {
                let resp = w::pill_group(ui, |ui| w::icon_toggle(ui, Icon::More, false, "More for text"));
                egui::Popup::from_toggle_button_response(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    for n in shown..3 {
                        out = paragraph_group(ui, app, &look, n, false).or(out.take());
                    }
                });
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(6.0);
            // only when there is room for it
            let g = ui.painter().layout_no_wrap(picked, egui::FontId::proportional(14.0), theme::palette(app.settings.look).muted);
            if g.size().x + 12.0 < ui.available_width() {
                ui.label(RichText::new(g.text()).size(14.0).color(theme::palette(app.settings.look).muted));
            }
        });
    });
    out
}

/// The left tool panel: tinted section bars that open to a list of tools.
/// The icon beside a tool in the sidebar, chosen from its name.
pub fn tool_icon(label: &str) -> Icon {
    let l = label.to_lowercase();
    let has = |w: &str| l.contains(w);
    if has("new tab") { Icon::NewTab }
    else if has("paragraph") || has("line spacing") { Icon::LineSpacing }
    else if has("gradient") { Icon::Gradient }
    else if has("table") { Icon::Table }
    else if has("new project") || has("new design") { Icon::New }
    else if has("add a page") { Icon::AddPage }
    else if has("this device") { Icon::Device }
    else if has("rulers") { Icon::Ruler }
    else if has("remove guideline") { Icon::Trash }
    else if has("guideline") { Icon::Guides }
    else if has("whole page") { Icon::Fit }
    else if has("dark or light") { Icon::Moon }
    else if has("getting around") { Icon::Arrow }
    else if has("report") { Icon::Bubble }
    else if has("updates") { Icon::Download }
    else if has("settings") { Icon::Settings }
    else if has("help") { Icon::Help }
    else if has("about") { Icon::Bulb }
    else if has("photo editor") { Icon::Camera }
    else if has("font") { Icon::Font }
    else if has("open") { Icon::Open }
    else if has("save as pdf") { Icon::Download }
    else if has("save as picture") { Icon::Picture }
    else if has("my art") && !has("save") { Icon::Heart }
    else if has("save") { Icon::Save }
    else if has("google") { Icon::Search }
    else if has("ai") && (has("picture") || has("create")) { Icon::Sparkle }
    else if has("from file") || has("my computer") { Icon::Open }
    else if has("touch up") { Icon::Bandage }
    else if has("border") { Icon::Border }
    else if has("backdrop") || has("page color") { Icon::FillColor }
    else if has("text box") { Icon::TextBox }
    else if has("headline") { Icon::Letter }
    else if has("text in a shape") { Icon::TextCircle }
    else if has("address book") { Icon::Book }
    else if has("address") || has("merge") { Icon::Envelope }
    else if has("text shape") { Icon::Arc }
    else if has("fit text") { Icon::Corners }
    else if has("speech") { Icon::Bubble }
    else if has("shadow") { Icon::Shadow }
    else if has("glow") { Icon::Glow }
    else if has("frame") { Icon::Frame }
    else if has("see-through") { Icon::Opacity }
    else if has("solid") { Icon::Solid }
    else if has("tint 100") { Icon::FillColor }
    else if has("tint") { Icon::Drop }
    else if has("seal") { Icon::Seal }
    else if has("flourish") { Icon::Flourish }
    else if has("initial") { Icon::InitialCap }
    else if has("number") { Icon::Number }
    else if has("signature") { Icon::Signature }
    else if has("replace") { Icon::Replace }
    else if has("crop") { Icon::Crop }
    else if has("color") { Icon::Palette }
    else if has("brightness") { Icon::Sun }
    else if has("red eye") { Icon::Eye }
    else if has("photo effects") { Icon::Wand }
    else if has("cut out") { Icon::Cut }
    else if has("line") { Icon::Line }
    else if has("rectangle") { Icon::Rectangle }
    else if has("oval") { Icon::Oval }
    else if has("star") { Icon::Star }
    else if has("heart") { Icon::Heart }
    else if has("more shapes") { Icon::Shapes }
    else if has("ungroup") { Icon::Ungroup }
    else if has("group") { Icon::Group }
    else if has("reminder") { Icon::Bell }
    else if has("calendar") { Icon::Calendar }
    else if has("preview") { Icon::Preview }
    else if has("print") { Icon::Print }
    else if has("page setup") { Icon::PageSetup }
    else if has("picture") { Icon::Picture }
    else if has("shape") || has("arrow") || has("cloud") || has("burst") { Icon::Shapes }
    else { Icon::Sparkle }
}

pub fn tool_panel(ui: &mut egui::Ui, app: &mut App) -> Option<Act> {
    let mut out = None;
    let pal = theme::palette(app.settings.look);
    // "Find a tool": typing shows every matching tool, from all sections.
    let find_id = egui::Id::new("find-a-tool");
    let mut find: String = ui.ctx().data(|d| d.get_temp(find_id)).unwrap_or_default();
    ui.add_space(6.0);
    crate::widgets::search(ui, &mut find, "Find a tool", ui.available_width());
    ui.ctx().data_mut(|d| d.insert_temp(find_id, find.clone()));
    ui.add_space(8.0);
    let words: Vec<String> = find.to_lowercase().split_whitespace().map(String::from).collect();
    let mut tool = |ui: &mut egui::Ui, app: &mut App, label: &str, act: Act, tip: &str, out: &mut Option<Act>| {
        let on = app.enabled(&act);
        let r = crate::widgets::tool_row(ui, tool_icon(label), label, on);
        if r.hovered() {
            app.hint = tip.to_string();
        }
        // Grayed out: say what to do first, here and in the status bar.
        let r = match app.why_disabled(&act) {
            Some(why) => {
                if r.hovered() {
                    app.hint = format!("{tip} — {why}.");
                }
                r.on_hover_text(why)
            }
            None => r.on_hover_text(tip),
        };
        if on && r.clicked() {
            *out = Some(act);
        }
    };
    egui::ScrollArea::vertical().show(ui, |ui| {
        if !words.is_empty() {
            let mut any = false;
            for sec in sections() {
                for (label, act, tip) in sec.tools {
                    let hay = format!("{} {} {}", label, tip, sec.title).to_lowercase();
                    if words.iter().all(|w| hay.contains(w.as_str())) {
                        tool(ui, app, label, act, tip, &mut out);
                        any = true;
                    }
                }
            }
            if !any {
                ui.label(RichText::new("No tools match. Try another word, or search everything at the top.").color(pal.muted));
            }
            return;
        }
        for (si, sec) in sections().into_iter().enumerate() {
            let open = app.open_sections.get(si).copied().unwrap_or(false);
            // Each section has its own color from the app icon.
            let hue = theme::HUES[si % theme::HUES.len()];
            let mut body = |ui: &mut egui::Ui, app: &mut App| {
                let resp = crate::widgets::section_bar(ui, sec.icon, hue, sec.title, open);
                if resp.clicked()
                    && let Some(o) = app.open_sections.get_mut(si)
                {
                    *o = !*o;
                }
                if open {
                    if sec.title == "Pictures" {
                        // Search straight from here: one step to Google Images.
                        ui.add_space(2.0);
                        let r = crate::widgets::search(ui, &mut app.picture_words, "Find pictures online", ui.available_width());
                        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !app.picture_words.trim().is_empty() {
                            out = Some(Act::SearchPictures(app.picture_words.clone()));
                        }
                        ui.add_space(4.0);
                    }
                    for (label, act, tip) in sec.tools.iter().cloned() {
                        tool(ui, app, label, act, tip, &mut out);
                    }
                    ui.add_space(2.0);
                }
            };
            if open {
                egui::Frame::new().fill(pal.section).corner_radius(16).inner_margin(egui::Margin::symmetric(4, 2)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    body(ui, app);
                });
            } else {
                body(ui, app);
            }
            ui.add_space(4.0);
        }
    });
    out
}

/// Every tool from the Classic tool panel, in its groups, as a plain list
/// (the Modern layout's All Tools drawer). Built from the same `sections()`,
/// so a tool added to one layout is in the other too.
pub fn all_tools(ui: &mut egui::Ui, app: &mut App) -> Option<Act> {
    let mut out = None;
    for sec in sections() {
        ui.add_space(4.0);
        ui.label(RichText::new(sec.title).bold());
        for (label, act, tip) in sec.tools {
            let mut r = ui.add_enabled(app.enabled(&act), egui::Button::new(label).frame(false));
            r = match app.why_disabled(&act) {
                Some(why) => r.on_disabled_hover_text(why),
                None => r.on_hover_text(tip),
            };
            if r.clicked() {
                out = Some(act);
            }
        }
    }
    out
}

/// Which tabs show, and how wide, given how wide each would like to be.
/// They shrink together, the widest first; when even narrow ones don't fit,
/// the rest are left out (for the "more" menu), but never the open one.
fn fit_tabs(want: &[f32], open: usize, room: f32) -> Vec<(usize, f32)> {
    const GAP: f32 = 4.0;
    const LEAST: f32 = 104.0;
    const MORE: f32 = 88.0;
    let mut shown: Vec<usize> = (0..want.len()).collect();
    if want.iter().map(|w| w.min(LEAST) + GAP).sum::<f32>() > room {
        let n = (((room - MORE) / (LEAST + GAP)).floor() as usize).clamp(1, want.len());
        shown.truncate(n);
        if !shown.contains(&open) {
            shown[n - 1] = open;
        }
    }
    let room = if shown.len() < want.len() { room - MORE } else { room } - GAP * shown.len() as f32;
    // The width that the wider ones come down to.
    let (mut left, mut cap) = (room, f32::MAX);
    let mut sizes: Vec<f32> = shown.iter().map(|i| want[*i]).collect();
    sizes.sort_by(f32::total_cmp);
    for (k, w) in sizes.iter().enumerate() {
        let each = left / (sizes.len() - k) as f32;
        if *w > each {
            cap = each.max(60.0);
            break;
        }
        left -= w;
    }
    shown.into_iter().map(|i| (i, want[i].min(cap))).collect()
}

/// Project tabs: click to switch, × to close, right-click for more, drag
/// to reorder, + for a new one.
pub fn tab_bar(ui: &mut egui::Ui, app: &mut App) -> Option<Act> {
    let mut out = None;
    let pal = theme::palette(app.settings.look);
    let views = app.tab_views();
    let drag_id = egui::Id::new("tab-drag");
    let mut rects = Vec::new();
    // What the saved note at the far right needs, and the + button. Where
    // there's little room, the note is just its dot.
    let dirty = views.get(app.active).is_some_and(|v| v.1);
    let (note, dot) = if dirty { ("Not saved yet", Color32::from_rgb(0xE0, 0x9A, 0x1F)) } else { ("All changes saved", Color32::from_rgb(0x2E, 0xA0, 0x5A)) };
    let measure = |words: &str, bold: bool| {
        let font = if bold { egui::FontId::new(14.5, egui::FontFamily::Name(crate::fonts::UI_BOLD.into())) } else { egui::FontId::proportional(14.5) };
        ui.painter().layout_no_wrap(words.to_string(), font, pal.text).size().x
    };
    let want: Vec<f32> = views.iter().enumerate().map(|(i, (name, dirty))| (measure(&format!("{}{}", if *dirty { "• " } else { "" }, name), i == app.active) + 52.0).clamp(96.0, 260.0)).collect();
    let least: f32 = want.iter().map(|w| w.min(104.0) + 4.0).sum();
    let all = ui.available_width() - 38.0;
    let note_width = measure(note, false) + 40.0;
    let spelled = least + note_width <= all;
    let shown = fit_tabs(&want, app.active, all - if spelled { note_width } else { 34.0 });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (i, w) in shown.iter().copied() {
            let (name, dirty) = &views[i];
            let active = i == app.active;
            let label = format!("{}{}", if *dirty { "• " } else { "" }, name);
            let font = if active { egui::FontId::new(14.5, egui::FontFamily::Name(crate::fonts::UI_BOLD.into())) } else { egui::FontId::proportional(14.5) };
            let (r, resp) = ui.allocate_exact_size(vec2(w, 34.0), Sense::click_and_drag());
            rects.push(r);
            // the open tab is a pill in the text color (as chosen buttons are)
            let t = theme::tones(app.settings.look);
            let fill = if active { pal.text } else if resp.hovered() { t.button } else { Color32::TRANSPARENT };
            ui.painter().rect_filled(r, egui::CornerRadius::same(17), fill);
            let ink = if active { pal.panel } else { pal.text };
            let mut job = egui::text::LayoutJob::simple_singleline(label.clone(), font, ink);
            job.wrap = egui::text::TextWrapping::truncate_at_width(w - 50.0);
            let words = ui.painter().layout_job(job);
            let cut = words.elided;
            ui.painter().galley(r.left_center() + vec2(18.0, -words.size().y / 2.0), words, ink);
            crate::widgets::named(&resp, egui::WidgetType::Button, Some(active), &label);
            let resp = if cut { resp.on_hover_text(name) } else { resp };
            let close = egui::Rect::from_center_size(r.right_center() - vec2(18.0, 0.0), vec2(20.0, 20.0));
            let over_close = resp.hover_pos().is_some_and(|p| close.contains(p));
            if over_close {
                ui.painter().circle_filled(close.center(), 10.0, if active { theme::mix(pal.text, pal.panel, 0.25) } else { t.button_hover });
            }
            if active || resp.hovered() {
                icons::paint(ui.painter(), close.shrink(4.0), Icon::Close, ink);
            }
            if resp.clicked() {
                out = Some(if over_close { Act::CloseTab(i) } else { Act::SwitchTab(i) });
            }
            if resp.middle_clicked() {
                out = Some(Act::CloseTab(i));
            }
            if resp.drag_started() {
                ui.ctx().data_mut(|d| d.insert_temp(drag_id, i));
            }
            resp.context_menu(|ui| {
                if ui.button("Rename...").clicked() {
                    app.dialogs.push(crate::dialogs::Dialog::RenameTab { index: i, name: name.clone() });
                    ui.close();
                }
                if ui.button("Duplicate").clicked() {
                    app.duplicate_tab(i);
                    ui.close();
                }
                if ui.button("Close").clicked() {
                    out = Some(Act::CloseTab(i));
                    ui.close();
                }
            });
        }
        let hidden: Vec<usize> = (0..views.len()).filter(|i| !shown.iter().any(|s| s.0 == *i)).collect();
        if !hidden.is_empty() {
            let t = theme::tones(app.settings.look);
            let (r, resp) = ui.allocate_exact_size(vec2(84.0, 34.0), Sense::click());
            ui.painter().rect_filled(r, 17.0, if resp.hovered() { t.button_hover } else { t.button });
            let words = format!("{} more", hidden.len());
            ui.painter().text(r.left_center() + vec2(14.0, 0.0), egui::Align2::LEFT_CENTER, &words, egui::FontId::proportional(14.5), pal.text);
            icons::paint(ui.painter(), egui::Rect::from_center_size(r.right_center() - vec2(16.0, 0.0), vec2(12.0, 12.0)), Icon::ChevronDown, pal.text);
            crate::widgets::named(&resp, egui::WidgetType::Button, None, &words);
            egui::Popup::menu(&resp).show(|ui| {
                for i in hidden {
                    let (name, dirty) = &views[i];
                    if ui.button(format!("{}{}", if *dirty { "• " } else { "" }, name)).clicked() {
                        out = Some(Act::SwitchTab(i));
                        ui.close();
                    }
                }
            });
        }
        let (r, resp) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::click());
        let t = theme::tones(app.settings.look);
        ui.painter().circle_filled(r.center(), 17.0, if resp.hovered() { t.button_hover } else { t.button });
        icons::paint(ui.painter(), r.shrink(9.0), Icon::Plus, pal.text);
        if resp.on_hover_text("New tab (Ctrl+T)").clicked() {
            out = Some(Act::NewTab);
        }
        // whether the open project is saved, at the far right
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(6.0);
            if spelled {
                ui.label(RichText::new(note).size(14.0).color(pal.muted));
            }
            let (d, resp) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
            ui.painter().circle_filled(d.center(), 4.5, dot);
            if !spelled {
                resp.on_hover_text(note);
            }
        });
    });
    // Drag to reorder.
    if let Some(from) = ui.ctx().data(|d| d.get_temp::<usize>(drag_id)) {
        let (down, pos) = ui.ctx().input(|i| (i.pointer.primary_down(), i.pointer.interact_pos()));
        if let Some(p) = pos {
            // where among the ones that show
            let to = rects.iter().position(|r| p.x < r.center().x).unwrap_or(rects.len().saturating_sub(1));
            let index = |k: usize| shown.get(k).map_or(0, |s| s.0);
            if down {
                if let Some(r) = rects.get(to) {
                    ui.painter().vline(if index(to) <= from { r.left() - 2.0 } else { r.right() + 2.0 }, r.y_range(), Stroke::new(3.0, pal.accent));
                }
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            } else {
                app.move_tab(from, index(to));
                ui.ctx().data_mut(|d| d.remove::<usize>(drag_id));
            }
        } else if !down {
            ui.ctx().data_mut(|d| d.remove::<usize>(drag_id));
        }
    }
    out
}

/// Page tabs under the page: Front / Inside / Back or Page 1, 2, ...
pub fn page_tabs(ui: &mut egui::Ui, app: &mut App) -> Option<Act> {
    let mut out = None;
    let pal = theme::palette(app.settings.look);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Pages:").weak());
        for (i, p) in app.doc.panels.clone().iter().enumerate() {
            let active = i == app.panel;
            let r = ui.add(egui::Button::selectable(active, RichText::new(&p.name).color(if active { pal.text } else { pal.muted })).min_size(vec2(70.0, 24.0)));
            if r.clicked() {
                out = Some(Act::Panel(i));
            }
            r.context_menu(|ui| page_menu(ui, app, i));
        }
        if ui.button("+ Page").on_hover_text("Add a page").clicked() {
            out = Some(Act::AddPanel);
        }
    });
    out
}

/// Rename, duplicate or delete a page (the page buttons' and the page
/// labels' right-click menu).
pub fn page_menu(ui: &mut egui::Ui, app: &mut App, i: usize) {
    let Some(name) = app.doc.panels.get(i).map(|p| p.name.clone()) else { return };
    if ui.button("Rename...").clicked() {
        app.dialogs.push(crate::dialogs::Dialog::RenamePage { index: i, name });
        ui.close();
    }
    if ui.button("Duplicate Page").clicked() {
        app.checkpoint();
        let mut copy = app.doc.panels[i].clone();
        copy.name = format!("{} copy", copy.name);
        for it in copy.items.iter_mut() {
            it.id = app.doc.fresh_id();
        }
        app.doc.panels.insert(i + 1, copy);
        app.guide_sel = None;
        ui.close();
    }
    if ui.add_enabled(app.doc.panels.len() > 1, egui::Button::new("Delete Page")).clicked() {
        app.checkpoint();
        app.doc.panels.remove(i);
        app.panel = app.panel.min(app.doc.panels.len() - 1);
        app.selected.clear();
        app.guide_sel = None;
        ui.close();
    }
    ui.separator();
    let guides = app.doc.panels.get(i).is_some_and(|p| !p.guides.is_empty());
    if ui.add_enabled(guides, egui::Button::new("Remove Guidelines")).clicked() {
        app.checkpoint();
        app.doc.panels[i].guides.clear();
        app.guide_sel = None;
        ui.close();
    }
}

/// The paper's everyday name, when it is a common size.
pub fn paper_name(app: &App) -> &'static str {
    let (wd, ht) = (app.doc.width, app.doc.height);
    let near = |a: f32, b: f32| (a - b).abs() < 0.02;
    let (lo, hi) = (wd.min(ht), wd.max(ht));
    if near(lo, 8.5) && near(hi, 11.0) {
        "Letter"
    } else if near(lo, 8.5) && near(hi, 14.0) {
        "Legal"
    } else if near(lo, 8.27) && near(hi, 11.69) {
        "A4"
    } else {
        "Custom size"
    }
}

pub fn status_bar(ui: &mut egui::Ui, app: &mut App) -> Option<Act> {
    use crate::widgets::{self as w, Face};
    let mut out = None;
    let pal = theme::palette(app.settings.look);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        w::pill_group(ui, |ui| {
            if w::toggle(ui, Face::Icon(Icon::Minus), false, "Zoom out (Ctrl+−)").clicked() {
                out = Some(Act::ZoomOut);
            }
            let (r, _) = ui.allocate_exact_size(vec2(52.0, 30.0), Sense::hover());
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, format!("{:.0}%", app.zoom * 100.0), egui::FontId::new(14.5, egui::FontFamily::Name(crate::fonts::UI_BOLD.into())), pal.text);
            if w::toggle(ui, Face::Icon(Icon::Plus), false, "Zoom in (Ctrl++)").clicked() {
                out = Some(Act::ZoomIn);
            }
        });
        w::pill_group(ui, |ui| {
            if w::toggle(ui, Face::Words("Fit"), false, "Fit the page in the window").clicked() {
                out = Some(Act::Fit);
            }
        });
        ui.add_space(6.0);
        let key = if cfg!(target_os = "macos") { "⌘K" } else { "Ctrl K" };
        let hint = if app.hint.is_empty() { format!("Press F1 for help · {key} to search") } else { app.hint.clone() };
        ui.label(RichText::new(hint).size(14.0).color(pal.muted));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(6.0);
            let (wd, ht) = (app.doc.width, app.doc.height);
            let near = |a: f32, b: f32| (a - b).abs() < 0.02;
            let paper = if near(wd.min(ht), 8.5) && near(wd.max(ht), 11.0) {
                "Letter · "
            } else if near(wd.min(ht), 8.5) && near(wd.max(ht), 14.0) {
                "Legal · "
            } else if near(wd.min(ht), 8.27) && near(wd.max(ht), 11.69) {
                "A4 · "
            } else {
                ""
            };
            let num = |v: f32| {
                let s = format!("{v:.2}");
                s.trim_end_matches('0').trim_end_matches('.').to_string()
            };
            let size = format!("{paper}{} × {} in", num(wd), num(ht));
            if ui.add(egui::Button::new(RichText::new(size).size(14.0).color(pal.muted)).frame(false)).on_hover_text("Page Setup: change the paper size").clicked() {
                out = Some(Act::PageSetup);
            }
            let name = if app.doc.panels.len() > 1 { format!("{} · ", app.page().name) } else { String::new() };
            ui.label(RichText::new(format!("{name}Page {} of {}", app.panel + 1, app.doc.panels.len())).size(14.0).color(pal.muted));
            if let Some((x, y)) = app.pointer_in {
                ui.add_space(8.0);
                ui.label(RichText::new(format!("{x:.2}, {y:.2} in")).size(14.0).color(pal.muted));
            }
        });
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tools listed together each get their own icon, and the stars only
    /// mean AI (they're also what a tool without an icon would get).
    #[test]
    fn tools_side_by_side_have_different_icons() {
        let mut groups: Vec<Vec<String>> = sections().iter().map(|s| s.tools.iter().map(|t| t.0.to_string()).collect()).collect();
        groups.push(crate::phone::settings_tools().iter().map(|t| t.0.to_string()).collect());
        // The drawers' tiles, read from where they're written.
        for drawer in include_str!("modern.rs").split(" => {\n").filter(|d| d.contains("t(ui, \"")) {
            groups.push(drawer.split("t(ui, \"").skip(1).map(|p| p.split('"').next().unwrap().to_string()).collect());
        }
        groups.push(["Google Images", "From this device", "From my computer", "Create with AI"].map(String::from).to_vec());
        assert!(groups.len() > 15);
        for g in groups {
            for (i, a) in g.iter().enumerate() {
                assert!(tool_icon(a) != Icon::Sparkle || a.contains("AI"), "{a} has no icon of its own");
                for b in &g[i + 1..] {
                    assert!(tool_icon(a) != tool_icon(b), "{a} and {b} look the same");
                }
            }
        }
    }
}
