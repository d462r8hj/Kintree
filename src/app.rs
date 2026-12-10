//! Main application: window layout (sidebar, toolbar, content, inspector),
//! navigation, file handling, undo and persistence.

use crate::grampsweb::{GrampsWeb, Settings};
use crate::model::*;
use crate::platform::{self, Inbox};
use crate::theme::{self, *};
use crate::ui::tree::TreeState;
use crate::ui::widgets;
use crate::{gedcom, gramps_xml, sample};
use egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, Frame, Layout, Margin, RichText, Sense,
    Stroke, Ui,
};
use egui_phosphor::regular as ic;

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Mode {
    Edit,
    Charts,
    Views,
    Reports,
    Lists,
    Publish,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum View {
    Overview,
    Tree,
    Persons,
    Families,
    Events,
    Places,
    Sources,
    Media,
    Notes,
    Fan,
    Pedigree,
    Stats,
    Map,
    Timeline,
    PersonReport,
    Ahnenliste,
    Surnames,
    Anniversaries,
    Plausibility,
    Export,
    GrampsWeb,
    Citations,
    Repositories,
    Tags,
    Relationship,
    Duplicates,
    Cleanup,
    DescendantReport,
    FamilyReport,
    Todos,
    Changes,
    NarrativeReport,
    RecordsReport,
    MarriageList,
    Home,
    Assistant,
    Search,
    Author,
    Quiz,
    Gallery,
    StatsChart,
    PersonList,
    EventList,
    FactList,
    PlaceList,
    SourceList,
    TodoList,
    TagList,
    Analysis,
    EventReport,
    RelativesReport,
    TimelineReport,
    TodayReport,
    StatusReport,
    Book,
    Website,
}

impl View {
    pub fn slug(&self) -> String {
        format!("{self:?}").to_lowercase()
    }
    pub fn title(&self) -> &'static str {
        crate::i18n::tr(self.title_de())
    }
    pub fn title_de(&self) -> &'static str {
        match self {
            View::Overview => "Bearbeitungsübersicht",
            View::Tree => "Interaktiver Baum",
            View::Persons => "Personen",
            View::Families => "Familien",
            View::Events => "Ereignisse",
            View::Places => "Orte",
            View::Sources => "Quellen",
            View::Media => "Medien",
            View::Notes => "Notizen",
            View::Fan => "Fächerdiagramm",
            View::Pedigree => "Vorfahrendiagramm",
            View::Stats => "Statistiken",
            View::Map => "Karte",
            View::Timeline => "Zeitleiste",
            View::PersonReport => "Personenbericht",
            View::Ahnenliste => "Ahnenliste",
            View::Surnames => "Familiennamen",
            View::Anniversaries => "Jahrestage",
            View::Plausibility => "Plausibilitätsprüfung",
            View::Export => "Import & Export",
            View::GrampsWeb => "Gramps Web",
            View::Citations => "Zitate",
            View::Repositories => "Archive",
            View::Tags => "Markierungen",
            View::Relationship => "Verwandtschaftsrechner",
            View::Duplicates => "Duplikate finden",
            View::Cleanup => "Aufräumen",
            View::DescendantReport => "Nachkommenbericht",
            View::FamilyReport => "Familienbericht",
            View::Todos => "Aufgaben",
            View::Changes => "Änderungen",
            View::NarrativeReport => "Erzählbericht",
            View::RecordsReport => "Besonderheiten",
            View::MarriageList => "Hochzeitenliste",
            View::Home => "Überblick",
            View::Assistant => "Rechercheassistent",
            View::Search => "Datenbanksuche",
            View::Author => "Informationen zum Autor",
            View::Quiz => "Quiz",
            View::Gallery => "Galerie",
            View::StatsChart => "Statistik",
            View::PersonList => "Personenliste",
            View::EventList => "Ereignisliste",
            View::FactList => "Faktenliste",
            View::PlaceList => "Orteliste",
            View::SourceList => "Quellenliste",
            View::TodoList => "Aufgabenliste",
            View::TagList => "Etiketten",
            View::Analysis => "Personenanalyse",
            View::EventReport => "Personenereignis-Bericht",
            View::RelativesReport => "Verwandtschafts-Bericht",
            View::TimelineReport => "Zeitlinien-Bericht",
            View::TodayReport => "Heute-Bericht",
            View::StatusReport => "Status-Bericht",
            View::Book => "Familienbuch",
            View::Website => "Webseiten",
        }
    }
    pub fn icon(&self) -> &'static str {
        match self {
            View::Overview => ic::SQUARES_FOUR,
            View::Tree => ic::TREE_STRUCTURE,
            View::Persons => ic::USER,
            View::Families => ic::USERS_THREE,
            View::Events => ic::CALENDAR_DOTS,
            View::Places => ic::MAP_PIN,
            View::Sources => ic::BOOKS,
            View::Media => ic::IMAGES,
            View::Notes => ic::NOTE,
            View::Fan => ic::CHART_PIE_SLICE,
            View::Pedigree => ic::TREE_VIEW,
            View::Stats => ic::CHART_BAR,
            View::Map => ic::GLOBE_HEMISPHERE_WEST,
            View::Timeline => ic::CHART_LINE,
            View::PersonReport => ic::FILE_TEXT,
            View::Ahnenliste => ic::LIST_NUMBERS,
            View::Surnames => ic::TEXT_AA,
            View::Anniversaries => ic::CAKE,
            View::Plausibility => ic::SEAL_CHECK,
            View::Export => ic::ARROWS_DOWN_UP,
            View::GrampsWeb => ic::CLOUD_ARROW_UP,
            View::Citations => ic::QUOTES,
            View::Repositories => ic::BANK,
            View::Tags => ic::TAG,
            View::Relationship => ic::GIT_FORK,
            View::Duplicates => ic::COPY,
            View::Cleanup => ic::BROOM,
            View::DescendantReport => ic::TREE_EVERGREEN,
            View::FamilyReport => ic::USERS_FOUR,
            View::Todos => ic::CHECK_SQUARE,
            View::Changes => ic::CLOCK_COUNTER_CLOCKWISE,
            View::NarrativeReport => ic::BOOK_OPEN_TEXT,
            View::RecordsReport => ic::TROPHY,
            View::MarriageList => ic::HEART,
            View::Home => ic::DOTS_NINE,
            View::Assistant => ic::MAGIC_WAND,
            View::Search => ic::MAGNIFYING_GLASS,
            View::Author => ic::PEN_NIB,
            View::Quiz => ic::QUESTION,
            View::Gallery => ic::IMAGES_SQUARE,
            View::StatsChart => ic::CHART_BAR,
            View::PersonList => ic::USER_LIST,
            View::EventList => ic::CALENDAR_DOTS,
            View::FactList => ic::LIST_DASHES,
            View::PlaceList => ic::MAP_PIN_AREA,
            View::SourceList => ic::BOOKS,
            View::TodoList => ic::CHECK_SQUARE,
            View::TagList => ic::TAG,
            View::Analysis => ic::CHART_PIE,
            View::EventReport => ic::CALENDAR_CHECK,
            View::RelativesReport => ic::USERS_THREE,
            View::TimelineReport => ic::CLOCK,
            View::TodayReport => ic::SUN,
            View::StatusReport => ic::INFO,
            View::Book => ic::BOOK_OPEN,
            View::Website => ic::GLOBE,
        }
    }
    /// Views that show the person inspector on the right.
    pub fn has_inspector(&self) -> bool {
        !matches!(
            self,
            View::Export
                | View::GrampsWeb
                | View::Overview
                | View::Stats
                | View::Home
                | View::Assistant
                | View::Author
                | View::Quiz
                | View::Book
                | View::Website
                | View::StatsChart
        )
    }
}

impl Mode {
    pub fn views(&self) -> &'static [View] {
        match self {
            Mode::Edit => &[
                View::Home,
                View::Tree,
                View::Persons,
                View::Places,
                View::Sources,
                View::Media,
                View::Families,
                View::Events,
                View::Citations,
                View::Repositories,
                View::Notes,
                View::Tags,
                View::Todos,
                View::Changes,
                View::Assistant,
                View::Search,
                View::Author,
                View::Cleanup,
                View::Duplicates,
            ],
            Mode::Charts => &[View::Home, View::Pedigree, View::Fan, View::Timeline, View::StatsChart, View::Relationship],
            Mode::Views => &[View::Home, View::Tree, View::Map, View::Gallery, View::Quiz, View::Stats],
            Mode::Reports => &[
                View::Home,
                View::PersonReport,
                View::EventReport,
                View::FamilyReport,
                View::RelativesReport,
                View::Ahnenliste,
                View::DescendantReport,
                View::NarrativeReport,
                View::TimelineReport,
                View::TodayReport,
                View::StatusReport,
            ],
            Mode::Lists => &[
                View::Home,
                View::PersonList,
                View::MarriageList,
                View::EventList,
                View::FactList,
                View::PlaceList,
                View::SourceList,
                View::TodoList,
                View::Anniversaries,
                View::Plausibility,
                View::RecordsReport,
                View::Analysis,
                View::TagList,
                View::Surnames,
            ],
            Mode::Publish => &[View::Home, View::Website, View::Book, View::Export, View::GrampsWeb],
        }
    }
    pub fn label(&self) -> &'static str {
        crate::i18n::tr(self.label_de())
    }
    pub fn label_de(&self) -> &'static str {
        match self {
            Mode::Edit => "Bearbeiten",
            Mode::Charts => "Diagramme",
            Mode::Views => "Ansichten",
            Mode::Reports => "Berichte",
            Mode::Lists => "Listen",
            Mode::Publish => "Publizieren",
        }
    }
    pub fn icon(&self) -> &'static str {
        match self {
            Mode::Edit => ic::PENCIL_SIMPLE,
            Mode::Charts => ic::TREE_STRUCTURE,
            Mode::Views => ic::EYE,
            Mode::Reports => ic::NEWSPAPER,
            Mode::Lists => ic::LIST_BULLETS,
            Mode::Publish => ic::UPLOAD_SIMPLE,
        }
    }
    pub fn color(&self) -> Color32 {
        match self {
            Mode::Edit => ACCENT,
            Mode::Charts => TEAL,
            Mode::Views => GREEN,
            Mode::Reports => Color32::from_rgb(0xe0, 0x7a, 0x1f),
            Mode::Lists => Color32::from_rgb(0xd0, 0x4f, 0x8c),
            Mode::Publish => Color32::from_rgb(0xa0, 0x4c, 0xd6),
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Sel {
    None,
    Person(Handle),
    Family(Handle),
    Event(Handle),
    Place(Handle),
    Source(Handle),
    Note(Handle),
    Media(Handle),
    Citation(Handle),
    Repository(Handle),
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
#[serde(default)]
struct Persisted {
    db_gz_b64: String,
    file_name: String,
    gramps_web: Settings,
    tree_3d: Option<bool>,
    onboarded: bool,
    path: Option<std::path::PathBuf>,
    lang: Option<crate::i18n::Lang>,
}

pub struct KintreeApp {
    pub db: Database,
    pub file_name: String,
    pub dirty: bool,
    pub mode: Mode,
    pub view: View,
    pub sel: Sel,
    pub focus: Option<Handle>,
    pub history: Vec<Handle>,
    pub hist_pos: usize,
    pub tree: TreeState,
    pub search: String,
    pub list_search: String,
    pub inspector_tab: usize,
    pub inbox: Inbox,
    pub toast: Option<(String, f64, bool)>,
    pub gw: GrampsWeb,
    pub compact: bool,
    pub show_sidebar: bool,
    pub show_inspector: bool,
    pub compact_detail: bool,
    pub confirm_delete: Option<Handle>,
    pub confirm_new: bool,
    pub undo: Vec<Database>,
    pub redo: Vec<Database>,
    pub map_view: crate::ui::places::MapState,
    pub rel_a: Option<Handle>,
    pub rel_b: Option<Handle>,
    pub exp_private: bool,
    pub exp_living: bool,
    pub person_filter: usize,
    pub tag_filter: Option<Handle>,
    pub dup_cache: Option<Vec<(Handle, Handle, u32)>>,
    pub onboarding: Option<crate::ui::onboarding::Onboarding>,
    pub search_state: crate::ui::workspace::SearchState,
    pub assistant: crate::ui::workspace::AssistantState,
    pub quiz: crate::ui::workspace::QuizState,
    pub stats_kind: usize,
    pub book_style: usize,
    pub onboarded: bool,
    #[cfg(target_os = "macos")]
    menu: Option<crate::mac_menu::MacMenu>,
}

impl KintreeApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        #[allow(unused_mut)]
        let mut app = Self::new_with(&cc.egui_ctx, cc.storage);
        #[cfg(target_os = "macos")]
        {
            app.menu = crate::mac_menu::MacMenu::install(&cc.egui_ctx);
            crate::mac_open::set_context(&cc.egui_ctx);
        }
        app
    }

    pub fn new_with(ctx: &egui::Context, storage: Option<&dyn eframe::Storage>) -> Self {
        theme::install(ctx);
        let persisted: Persisted = storage
            .and_then(|s| eframe::get_value(s, "kintree")).or_else(|| storage.and_then(|s| eframe::get_value(s, "ahnenwerk")))
            .unwrap_or_default();
        crate::i18n::set_lang(persisted.lang.unwrap_or_else(crate::i18n::system_lang));
        let mut file_name = persisted.file_name.clone();
        let mut db = platform::b64_decode(&persisted.db_gz_b64)
            .filter(|b| !b.is_empty())
            .and_then(|b| gramps_xml::import_bytes(&b).ok())
            .unwrap_or_else(|| {
                file_name = "Familie Brandt (Beispiel)".into();
                sample::sample_database()
            });
        db.path = persisted.path.clone();
        let mut app = Self {
            db,
            file_name,
            dirty: false,
            mode: Mode::Edit,
            view: View::Tree,
            sel: Sel::None,
            focus: None,
            history: vec![],
            hist_pos: 0,
            tree: TreeState::default(),
            search: String::new(),
            list_search: String::new(),
            inspector_tab: 0,
            inbox: platform::new_inbox(),
            toast: None,
            gw: GrampsWeb::new(persisted.gramps_web),
            compact: false,
            show_sidebar: false,
            show_inspector: true,
            compact_detail: false,
            confirm_delete: None,
            confirm_new: false,
            undo: vec![],
            redo: vec![],
            map_view: Default::default(),
            rel_a: None,
            rel_b: None,
            exp_private: false,
            exp_living: false,
            person_filter: 0,
            tag_filter: None,
            dup_cache: None,
            onboarding: None,
            search_state: Default::default(),
            assistant: Default::default(),
            quiz: Default::default(),
            stats_kind: 0,
            book_style: 1,
            onboarded: persisted.onboarded,
            #[cfg(target_os = "macos")]
            menu: None,
        };
        if !persisted.onboarded && persisted.db_gz_b64.is_empty() {
            app.start_onboarding();
        }
        if let Some(t) = persisted.tree_3d {
            app.tree.iso = t;
        }
        app.reset_focus();
        app
    }

    /// Deep links like `#view=fan&person=I0003&tree=2d` (web).
    pub fn apply_route(&mut self, route: &str) {
        for part in route.trim_start_matches('#').split('&') {
            let (k, v) = part.split_once('=').unwrap_or((part, ""));
            match k {
                "view" => {
                    let all = [
                        Mode::Edit,
                        Mode::Charts,
                        Mode::Views,
                        Mode::Reports,
                        Mode::Lists,
                        Mode::Publish,
                    ];
                    for m in all {
                        if let Some(view) = m.views().iter().find(|x| x.slug() == v) {
                            self.mode = m;
                            self.view = *view;
                            break;
                        }
                    }
                }
                "person" => {
                    if let Some(h) = self
                        .db
                        .people
                        .values()
                        .find(|p| p.id == v)
                        .map(|p| p.handle.clone())
                    {
                        self.focus_person(&h);
                    }
                }
                "mode" => {
                    for m in [Mode::Edit, Mode::Charts, Mode::Views, Mode::Reports, Mode::Lists, Mode::Publish] {
                        if format!("{m:?}").to_lowercase() == v {
                            self.mode = m;
                        }
                    }
                }
                "lang" => crate::i18n::set_lang(if v == "en" { crate::i18n::Lang::En } else { crate::i18n::Lang::De }),
                "tree" => self.tree.iso = v != "2d",
                "sidebar" => self.show_sidebar = v == "1",
                "detail" => self.compact_detail = v == "1",
                "onboarding" => {
                    if v == "0" {
                        self.onboarding = None;
                    } else {
                        self.start_onboarding();
                        if let (Some(o), Ok(step)) = (self.onboarding.as_mut(), v.parse::<usize>()) {
                            o.step = step.saturating_sub(1).min(4);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    pub fn reset_focus(&mut self) {
        self.focus = self.db.home_or_first();
        if let Some(f) = self.focus.clone() {
            self.sel = Sel::Person(f.clone());
            self.history = vec![f];
            self.hist_pos = 0;
        } else {
            self.sel = Sel::None;
            self.history.clear();
        }
        self.tree.recenter = true;
    }

    // ---------------- navigation ----------------

    pub fn selected_person(&self) -> Option<Handle> {
        match &self.sel {
            Sel::Person(h) if self.db.people.contains_key(h) => Some(h.clone()),
            _ => None,
        }
    }

    /// Select a person (inspector), remembering it in the back/forward history.
    pub fn select_person(&mut self, h: &Handle) {
        if !self.db.people.contains_key(h) {
            return;
        }
        self.sel = Sel::Person(h.clone());
        if self.history.get(self.hist_pos) != Some(h) {
            self.history.truncate(self.hist_pos + 1);
            self.history.push(h.clone());
            self.hist_pos = self.history.len() - 1;
        }
        if self.compact {
            self.compact_detail = true;
        }
    }

    /// Re-root charts on a person.
    pub fn focus_person(&mut self, h: &Handle) {
        self.focus = Some(h.clone());
        self.tree.recenter = true;
        self.select_person(h);
        if self.compact {
            self.compact_detail = false;
        }
    }

    pub fn go(&mut self, view: View) {
        self.view = view;
        self.compact_detail = false;
        if self.compact {
            self.show_sidebar = false;
        }
        if view == View::Tree {
            if let Some(p) = self.selected_person() {
                if self.focus.as_ref() != Some(&p) {
                    self.focus = Some(p);
                    self.tree.recenter = true;
                }
            }
        }
    }

    fn back(&mut self) {
        if self.hist_pos > 0 {
            self.hist_pos -= 1;
            let h = self.history[self.hist_pos].clone();
            self.sel = Sel::Person(h.clone());
            self.focus = Some(h);
            self.tree.recenter = true;
        }
    }

    fn forward(&mut self) {
        if self.hist_pos + 1 < self.history.len() {
            self.hist_pos += 1;
            let h = self.history[self.hist_pos].clone();
            self.sel = Sel::Person(h.clone());
            self.focus = Some(h);
            self.tree.recenter = true;
        }
    }

    // ---------------- editing helpers ----------------

    /// Save an undo snapshot before a structural change.
    pub fn snapshot(&mut self) {
        self.dup_cache = None;
        self.undo.push(self.db.clone());
        if self.undo.len() > 30 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.dirty = true;
    }

    pub fn do_undo(&mut self) {
        if let Some(prev) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.db, prev));
            self.after_db_change();
            self.notify(crate::i18n::tr("Rückgängig gemacht"), true);
        }
    }

    pub fn do_redo(&mut self) {
        if let Some(next) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.db, next));
            self.after_db_change();
        }
    }

    fn after_db_change(&mut self) {
        self.dirty = true;
        if let Some(f) = &self.focus {
            if !self.db.people.contains_key(f) {
                self.focus = self.db.home_or_first();
            }
        }
        let valid = match &self.sel {
            Sel::Person(h) => self.db.people.contains_key(h),
            Sel::Family(h) => self.db.families.contains_key(h),
            Sel::Event(h) => self.db.events.contains_key(h),
            Sel::Place(h) => self.db.places.contains_key(h),
            Sel::Source(h) => self.db.sources.contains_key(h),
            Sel::Note(h) => self.db.notes.contains_key(h),
            Sel::Media(h) => self.db.media.contains_key(h),
            Sel::Citation(h) => self.db.citations.contains_key(h),
            Sel::Repository(h) => self.db.repositories.contains_key(h),
            Sel::None => true,
        };
        if !valid {
            self.sel = self.focus.clone().map(Sel::Person).unwrap_or(Sel::None);
        }
        self.history.retain(|h| self.db.people.contains_key(h));
        self.hist_pos = self.hist_pos.min(self.history.len().saturating_sub(1));
    }

    pub fn notify(&mut self, msg: impl Into<String>, ok: bool) {
        self.toast = Some((msg.into(), f64::NAN, ok));
    }

    /// Add a new relative of `of`: kind = "father" | "mother" | "partner" | "child" | "sibling".
    pub fn add_relative(&mut self, of: &Handle, kind: &str) {
        let Some(p) = self.db.people.get(of).cloned() else {
            return;
        };
        self.snapshot();
        let sur = p.name.surname();
        let new = match kind {
            "father" => {
                let n = self.db.add_person("", &sur, Gender::Male);
                let fam = match self.db.main_parent_family(of) {
                    Some(f) => f,
                    None => {
                        let f = self.db.add_family(None, None);
                        self.db.add_child(&f, of);
                        f
                    }
                };
                if let Some(old) = self.db.families.get(&fam).and_then(|f| f.father.clone()) {
                    // already has a father: create separate family
                    let _ = old;
                    let f2 = self.db.add_family(Some(n.clone()), None);
                    self.db.add_child(&f2, of);
                } else {
                    self.db.families.get_mut(&fam).unwrap().father = Some(n.clone());
                    self.db.people.get_mut(&n).unwrap().parent_in.push(fam);
                }
                n
            }
            "mother" => {
                let n = self.db.add_person("", "", Gender::Female);
                let fam = match self.db.main_parent_family(of) {
                    Some(f) => f,
                    None => {
                        let f = self.db.add_family(None, None);
                        self.db.add_child(&f, of);
                        f
                    }
                };
                if self
                    .db
                    .families
                    .get(&fam)
                    .and_then(|f| f.mother.clone())
                    .is_some()
                {
                    let f2 = self.db.add_family(None, Some(n.clone()));
                    self.db.add_child(&f2, of);
                } else {
                    self.db.families.get_mut(&fam).unwrap().mother = Some(n.clone());
                    self.db.people.get_mut(&n).unwrap().parent_in.push(fam);
                }
                n
            }
            "partner" => {
                let g = match p.gender {
                    Gender::Male => Gender::Female,
                    Gender::Female => Gender::Male,
                    Gender::Unknown => Gender::Unknown,
                };
                let n = self.db.add_person("", "", g);
                // fill an existing family without partner first
                let free = p
                    .parent_in
                    .iter()
                    .find(|f| {
                        self.db
                            .families
                            .get(*f)
                            .map(|fam| self.db.spouse_in(fam, of).is_none())
                            .unwrap_or(false)
                    })
                    .cloned();
                if let Some(f) = free {
                    let fam = self.db.families.get_mut(&f).unwrap();
                    if fam.father.is_none() && fam.mother.as_ref() == Some(of) {
                        fam.father = Some(n.clone());
                    } else {
                        fam.mother = Some(n.clone());
                    }
                    self.db.people.get_mut(&n).unwrap().parent_in.push(f);
                } else if p.gender == Gender::Female {
                    self.db.add_family(Some(n.clone()), Some(of.clone()));
                } else {
                    self.db.add_family(Some(of.clone()), Some(n.clone()));
                }
                n
            }
            "child" => {
                let child_sur = if p.gender == Gender::Male || p.gender == Gender::Unknown {
                    sur.clone()
                } else {
                    p.parent_in
                        .first()
                        .and_then(|f| self.db.families.get(f))
                        .and_then(|f| f.father.clone())
                        .and_then(|h| self.db.people.get(&h))
                        .map(|f| f.name.surname())
                        .unwrap_or(sur.clone())
                };
                let n = self.db.add_person("", &child_sur, Gender::Unknown);
                let fam = match p.parent_in.first() {
                    Some(f) => f.clone(),
                    None => {
                        if p.gender == Gender::Female {
                            self.db.add_family(None, Some(of.clone()))
                        } else {
                            self.db.add_family(Some(of.clone()), None)
                        }
                    }
                };
                self.db.add_child(&fam, &n);
                n
            }
            _ => {
                // sibling
                let n = self.db.add_person("", &sur, Gender::Unknown);
                let fam = match self.db.main_parent_family(of) {
                    Some(f) => f,
                    None => {
                        let f = self.db.add_family(None, None);
                        self.db.add_child(&f, of);
                        f
                    }
                };
                self.db.add_child(&fam, &n);
                n
            }
        };
        self.select_person(&new);
        self.inspector_tab = 0;
        self.show_inspector = true;
        self.tree.recenter = false;
        self.notify(crate::i18n::tr("Neue Person angelegt – Namen rechts eintragen"), true);
    }

    pub fn add_unrelated_person(&mut self) {
        self.snapshot();
        let h = self.db.add_person("", "", Gender::Unknown);
        if self.focus.is_none() {
            self.focus = Some(h.clone());
        }
        self.select_person(&h);
        self.show_inspector = true;
        self.inspector_tab = 0;
    }

    // ---------------- files ----------------

    pub fn load_bytes(&mut self, name: &str, bytes: &[u8]) -> bool {
        let lower = name.to_lowercase();
        let is_ged = lower.ends_with(".ged")
            || lower.ends_with(".gedcom")
            || bytes.starts_with(b"0 HEAD")
            || bytes.starts_with(b"\xef\xbb\xbf0 HEAD");
        let res = if lower.ends_with(".gpkg") {
            gramps_xml::import_gpkg(bytes)
        } else if is_ged {
            gedcom::import_bytes(bytes)
        } else {
            gramps_xml::import_bytes(bytes)
        };
        match res {
            Ok(db) => {
                self.undo.push(std::mem::replace(&mut self.db, db));
                self.redo.clear();
                self.file_name = name
                    .trim_end_matches(".gramps")
                    .trim_end_matches(".ged")
                    .to_string();
                self.dirty = false;
                self.reset_focus();
                self.notify(
                    crate::tf!("„{}“ geöffnet: {} Personen, {} Familien", name, self.db.people.len(), self.db.families.len()),
                    true,
                );
                true
            }
            Err(e) => {
                self.notify(crate::tf!("Konnte „{}“ nicht öffnen: {}", name, e), false);
                false
            }
        }
    }

    /// Open a file by path (file dialog, drag & drop, command line).
    pub fn load_path(&mut self, path: &std::path::Path) {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        match std::fs::read(path) {
            Ok(bytes) => {
                if self.load_bytes(&name, &bytes) {
                    // a file the user opened replaces the welcome screen
                    self.onboarding = None;
                    self.onboarded = true;
                    if name.to_lowercase().ends_with(".gramps") {
                        self.db.path = Some(path.to_path_buf());
                    }
                }
            }
            Err(e) => self.notify(crate::tf!("Konnte „{}“ nicht öffnen: {}", name, e), false),
        }
    }

    /// ⌘S: write back to the known .gramps file, otherwise ask for one.
    /// Always saves the whole tree; the privacy filters only apply to exports.
    pub fn save_document(&mut self, ask: bool) {
        let bytes = gramps_xml::export_gz(&self.db);
        if let Some(path) = self.db.path.clone().filter(|_| !ask) {
            match platform::write_replacing(&path, &bytes) {
                Ok(()) => {
                    self.dirty = false;
                    self.notify(format!("Gesichert: {}", path.display()), true);
                }
                Err(e) => self.notify(crate::tf!("Konnte nicht sichern: {}", e), false),
            }
            return;
        }
        let base = match self.file_name.trim() {
            "" => "Stammbaum".to_string(),
            n => n.replace(['/', '\\', ':'], "_"),
        };
        match platform::save_file(&format!("{base}.gramps"), bytes) {
            Ok((message, path)) => {
                if let Some(stem) = path.as_ref().and_then(|p| p.file_stem()) {
                    self.file_name = stem.to_string_lossy().into_owned();
                }
                self.db.path = path;
                self.dirty = false;
                self.notify(message, true);
            }
            Err(e) if e == "Abgebrochen" => {}
            Err(e) => self.notify(e, false),
        }
    }

    #[cfg(target_os = "macos")]
    fn menu_actions(&mut self, ctx: &egui::Context) {
        let ids = self.menu.as_ref().map(|m| m.drain()).unwrap_or_default();
        for id in ids {
            match id.as_str() {
                "quit" => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                "new_tree" => self.confirm_new = true,
                "new_person" => self.add_unrelated_person(),
                "open" => self.open_dialog(ctx),
                "save" => self.save_document(false),
                "save_as" => self.save_document(true),
                "export_ged" => self.export("ged"),
                "export_gpkg" => self.export("gpkg"),
                "export_csv" => self.export("csv"),
                "undo" => self.do_undo(),
                "redo" => self.do_redo(),
                "inspector" => self.show_inspector = !self.show_inspector,
                "onboarding" => self.start_onboarding(),
                _ => {}
            }
        }
    }

    pub fn export(&mut self, kind: &str) {
        let base = if self.file_name.trim().is_empty() {
            "Stammbaum".to_string()
        } else {
            self.file_name.replace(['/', '\\', ':'], "_")
        };
        let filtered;
        let db = if self.exp_private || self.exp_living {
            filtered = crate::tools::filtered_copy(&self.db, self.exp_private, self.exp_living);
            &filtered
        } else {
            &self.db
        };
        let (name, bytes) = match kind {
            "ged" => (format!("{base}.ged"), gedcom::export_string(db).into_bytes()),
            "xml" => (format!("{base}.gramps.xml"), gramps_xml::export_string(db).into_bytes()),
            "csv" => (format!("{base}.csv"), crate::tools::export_csv(db).into_bytes()),
            "gpkg" => (format!("{base}.gpkg"), gramps_xml::export_gpkg(db)),
            _ => (format!("{base}.gramps"), gramps_xml::export_gz(db)),
        };
        match platform::save_file(&name, bytes) {
            Ok((m, _)) => {
                if kind == "gramps" {
                    self.dirty = false;
                }
                self.notify(m, true)
            }
            Err(e) if e == "Abgebrochen" => {}
            Err(e) => self.notify(e, false),
        }
    }

    pub fn open_dialog(&mut self, ctx: &egui::Context) {
        if platform::has_file_dialogs() {
            platform::open_file(self.inbox.clone(), ctx.clone());
        } else {
            self.notify(crate::i18n::tr("Auf diesem Gerät bitte über Gramps Web laden."), false);
        }
    }

    pub fn new_empty(&mut self) {
        self.undo.push(std::mem::take(&mut self.db));
        self.file_name = "Neuer Stammbaum".into();
        self.dirty = false;
        let h = self.db.add_person("", "", Gender::Unknown);
        self.db.header.home_person = Some(h);
        self.reset_focus();
        self.view = View::Tree;
        self.notify(
            "Neuer Stammbaum angelegt. Trage rechts die erste Person ein.",
            true,
        );
    }

    pub fn load_sample(&mut self) {
        self.undo
            .push(std::mem::replace(&mut self.db, sample::sample_database()));
        self.file_name = "Familie Brandt (Beispiel)".into();
        self.dirty = false;
        self.reset_focus();
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        use egui::{Key, KeyboardShortcut, Modifiers};
        let cmd = Modifiers::COMMAND;
        if ctx.input_mut(|i| {
            i.consume_shortcut(&KeyboardShortcut::new(cmd | Modifiers::SHIFT, Key::Z))
        }) {
            self.do_redo();
        }
        if ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(cmd, Key::Z))) {
            if !ctx.egui_wants_keyboard_input() {
                self.do_undo();
            }
        }
        if ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(cmd, Key::O))) {
            self.open_dialog(ctx);
        }
        if ctx.input_mut(|i| {
            i.consume_shortcut(&KeyboardShortcut::new(cmd | Modifiers::SHIFT, Key::S))
        }) {
            self.save_document(true);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(cmd, Key::S))) {
            self.save_document(false);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(cmd, Key::N))) {
            self.add_unrelated_person();
        }
    }

    // ---------------- layout ----------------

    fn sidebar(&mut self, ui: &mut Ui) {
        let native_mac = cfg!(target_os = "macos");
        ui.add_space(if native_mac { 12.0 } else { 14.0 });
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            if !native_mac && !self.compact {
                // decorative window controls for the macOS look (web, other systems use their own)
                for c in [
                    Color32::from_rgb(0xff, 0x5f, 0x57),
                    Color32::from_rgb(0xfe, 0xbc, 0x2e),
                    Color32::from_rgb(0x28, 0xc8, 0x40),
                ] {
                    let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 6.0, c);
                    ui.painter().circle_stroke(
                        r.center(),
                        6.0,
                        Stroke::new(0.5, Color32::from_black_alpha(30)),
                    );
                }
            } else if native_mac {
                ui.add_space(64.0);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if self.compact {
                    if small_icon(ui, ic::X, crate::i18n::tr("Schließen")).clicked() {
                        self.show_sidebar = false;
                    }
                }
                if small_icon(ui, ic::FLOPPY_DISK, crate::i18n::tr("Sichern (⌘S)")).clicked() {
                    self.save_document(false);
                }
                if small_icon(ui, ic::FOLDER_OPEN, crate::i18n::tr("Öffnen (⌘O)")).clicked() {
                    let ctx = ui.ctx().clone();
                    self.open_dialog(&ctx);
                }
                if small_icon(ui, ic::ARROW_COUNTER_CLOCKWISE, crate::i18n::tr("Rückgängig (⌘Z)")).clicked() {
                    self.do_undo();
                }
            });
        });
        ui.add_space(12.0);

        // mode tiles (3 x 2)
        let modes = [
            Mode::Edit,
            Mode::Charts,
            Mode::Views,
            Mode::Reports,
            Mode::Lists,
            Mode::Publish,
        ];
        let w = ui.available_width();
        let tile_w = ((w - 16.0) / 3.0).floor();
        for row in modes.chunks(3) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for m in row {
                    let sel = self.mode == *m;
                    let (rect, resp) = ui.allocate_exact_size(vec2(tile_w, 50.0), Sense::click());
                    let p = ui.painter();
                    let bg = if sel {
                        ACCENT
                    } else if resp.hovered() {
                        Color32::from_rgb(0xf8, 0xf9, 0xfb)
                    } else {
                        Color32::WHITE
                    };
                    p.rect(
                        rect,
                        CornerRadius::same(9),
                        bg,
                        Stroke::new(if sel { 0.0 } else { 1.0 }, Color32::from_black_alpha(12)),
                        egui::StrokeKind::Inside,
                    );
                    if !sel {
                        p.rect_filled(
                            rect.translate(vec2(0.0, 1.0)),
                            CornerRadius::same(9),
                            Color32::from_black_alpha(0),
                        );
                    }
                    p.text(
                        rect.center() - vec2(0.0, 7.0),
                        Align2::CENTER_CENTER,
                        m.icon(),
                        regular(20.0),
                        if sel { Color32::WHITE } else { m.color() },
                    );
                    p.text(
                        rect.center() + vec2(0.0, 14.0),
                        Align2::CENTER_CENTER,
                        m.label(),
                        regular(10.0),
                        if sel { Color32::WHITE } else { TEXT_2 },
                    );
                    if resp
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        self.mode = *m;
                        self.go(View::Home);
                    }
                }
            });
            ui.add_space(4.0);
        }
        ui.add_space(6.0);
        let r = widgets::search_field(ui, &mut self.search, crate::i18n::tr("Suchen"), ui.available_width());
        if r.changed() && !self.search.is_empty() {
            self.list_search = self.search.clone();
            self.mode = Mode::Edit;
            self.go(View::Persons);
        }
        ui.add_space(10.0);
        ui.label(
            RichText::new(self.mode.label())
                .size(11.0)
                .color(TEXT_3)
                .font(semibold(11.0)),
        );
        ui.add_space(2.0);

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                widgets::set_selection_color(self.mode.color());
                for v in self.mode.views() {
                    let sub = match v {
                        View::Duplicates => self.dup_cache.as_ref().map(|d| crate::tf!("{} Vorschläge", d.len())).unwrap_or_default(),
                        View::Tree
                        | View::Fan
                        | View::Pedigree
                        | View::PersonReport
                        | View::Ahnenliste
                        | View::Timeline => self
                            .focus
                            .as_ref()
                            .map(|h| self.db.name_of(h))
                            .unwrap_or_default(),
                        _ => self.view_count(*v),
                    };
                    let col = self.mode.color();
                    if widgets::list_row(
                        ui,
                        self.view == *v,
                        false,
                        Some((v.icon(), col)),
                        &if *v == View::Home { crate::tf!("Überblick {}", self.mode.label()) } else { v.title().to_string() },
                        &sub,
                        "",
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                    {
                        self.go(*v);
                    }
                }
                widgets::set_selection_color(ACCENT);
                // favourites (Gramps: bookmarks)
                let favs: Vec<(Handle, String, String, Gender)> = self
                    .db
                    .header
                    .bookmarks
                    .iter()
                    .filter_map(|h| self.db.people.get(h).map(|p| (h.clone(), p.name.full(), self.db.lifespan(p), p.gender)))
                    .collect();
                if !favs.is_empty() {
                    ui.add_space(10.0);
                    ui.label(RichText::new(crate::i18n::tr("Favoriten")).size(11.0).color(TEXT_3).font(semibold(11.0)));
                    for (h, n, l, g) in favs {
                        let sel = self.selected_person().as_ref() == Some(&h);
                        if widgets::list_row(ui, sel, false, Some((ic::STAR, YELLOW)), &n, &l, "")
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            let _ = g;
                            self.focus_person(&h);
                        }
                    }
                }
            });
    }

    fn toolbar(&mut self, ui: &mut Ui) {
        let rect = ui.max_rect();
        // drag window by the toolbar (native, full-size content view)
        let bg = ui.interact(
            rect,
            ui.scope_id().with("toolbar_drag"),
            Sense::click_and_drag(),
        );
        if bg.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if bg.double_clicked() {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Maximized(true));
        }
        ui.horizontal_centered(|ui| {
            ui.add_space(8.0);
            if self.compact {
                if self.compact_detail {
                    if ui.add(egui::Button::new(RichText::new(format!("{} {}", ic::CARET_LEFT, crate::i18n::tr("Zurück"))).color(ACCENT)).frame(false)).clicked() {
                        self.compact_detail = false;
                    }
                } else if small_icon(ui, ic::LIST, crate::i18n::tr("Navigation")).clicked() {
                    self.show_sidebar = !self.show_sidebar;
                }
            } else {
                let can_back = self.hist_pos > 0;
                let can_fwd = self.hist_pos + 1 < self.history.len();
                if ui.add_enabled(can_back, egui::Button::new(RichText::new(ic::CARET_LEFT).size(16.0)).frame(false)).on_hover_text(crate::i18n::tr("Zurück")).clicked() {
                    self.back();
                }
                if ui.add_enabled(can_fwd, egui::Button::new(RichText::new(ic::CARET_RIGHT).size(16.0)).frame(false)).on_hover_text(crate::i18n::tr("Vorwärts")).clicked() {
                    self.forward();
                }
            }
            // breadcrumb / title
            let title_person = self.focus.as_ref().map(|h| self.db.name_of(h)).unwrap_or_default();
            let fam = if self.file_name.is_empty() { "Stammbaum".to_string() } else { self.file_name.clone() };
            let avail = ui.available_width();
            ui.allocate_ui_with_layout(vec2(avail, 30.0), Layout::left_to_right(Align::Center), |ui| {
                let right_w = if self.compact { 60.0 } else { 120.0 };
                let mid_w = ui.available_width() - right_w;
                ui.allocate_ui_with_layout(vec2(mid_w, 30.0), Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| {
                    ui.horizontal_centered(|ui| {
                        if !self.compact {
                            ui.label(RichText::new(ic::FILE_TEXT).color(ACCENT));
                            ui.label(RichText::new(format!("{fam}{}", if self.dirty { " •" } else { "" })).font(semibold(13.0)));
                            ui.label(RichText::new(ic::CARET_RIGHT).color(TEXT_3).size(11.0));
                        }
                        ui.label(RichText::new(self.view.icon()).color(self.mode.color()));
                        let t = if matches!(self.view, View::Tree | View::Fan | View::Pedigree | View::Timeline | View::PersonReport | View::Ahnenliste) && !title_person.is_empty() {
                            format!("{} {}", self.view.title(), title_person)
                        } else {
                            self.view.title().to_string()
                        };
                        ui.label(RichText::new(widgets::ellipsize(&t, mid_w - 60.0, 7.0)).font(semibold(13.0)));
                    });
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(6.0);
                    if self.compact {
                        if self.selected_person().is_some() && !self.compact_detail && small_icon(ui, ic::INFO, crate::i18n::tr("Details")).clicked() {
                            self.compact_detail = true;
                        }
                    } else {
                        if small_icon(ui, ic::SIDEBAR_SIMPLE, crate::i18n::tr("Inspektor ein/aus")).clicked() {
                            self.show_inspector = !self.show_inspector;
                        }
                        if small_icon(ui, ic::USER_PLUS, crate::i18n::tr("Neue Person (⌘N)")).clicked() {
                            self.add_unrelated_person();
                        }
                        if small_icon(ui, ic::QUESTION, crate::i18n::tr("Hilfe")).clicked() {
                            self.notify(crate::i18n::tr("Tipp: Klick wählt eine Person, Doppelklick stellt sie in den Mittelpunkt. Ziehen verschiebt, Mausrad/Pinch zoomt."), true);
                        }
                    }
                });
            });
        });
    }

    fn central(&mut self, ui: &mut Ui) {
        match self.view {
            View::Tree => self.view_tree(ui),
            View::Fan => self.view_fan(ui),
            View::Pedigree => self.view_pedigree(ui),
            View::Map => self.view_map(ui),
            View::Home => self.view_home(ui),
            _ => {
                Frame::new()
                    .inner_margin(Margin::symmetric(if self.compact { 12 } else { 22 }, 14))
                    .show(ui, |ui| match self.view {
                        View::Overview => self.view_overview(ui),
                        View::Persons => self.view_persons(ui),
                        View::Families => self.view_families(ui),
                        View::Events => self.view_events(ui),
                        View::Places => self.view_places(ui),
                        View::Sources => self.view_sources(ui),
                        View::Media => self.view_media(ui),
                        View::Notes => self.view_notes(ui),
                        View::Stats => self.view_stats(ui),
                        View::Timeline => self.view_timeline(ui),
                        View::PersonReport => self.view_person_report(ui),
                        View::Ahnenliste => self.view_ahnenliste(ui),
                        View::Surnames => self.view_surnames(ui),
                        View::Anniversaries => self.view_anniversaries(ui),
                        View::Plausibility => self.view_plausibility(ui),
                        View::Export => self.view_export(ui),
                        View::Citations => self.view_citations(ui),
                        View::Repositories => self.view_repositories(ui),
                        View::Tags => self.view_tags(ui),
                        View::Relationship => self.view_relationship(ui),
                        View::Duplicates => self.view_duplicates(ui),
                        View::Cleanup => self.view_cleanup(ui),
                        View::DescendantReport => self.view_descendant_report(ui),
                        View::FamilyReport => self.view_family_report(ui),
                        View::Todos => self.view_todos(ui),
                        View::Changes => self.view_changes(ui),
                        View::NarrativeReport => self.view_narrative_report(ui),
                        View::RecordsReport => self.view_records_report(ui),
                        View::MarriageList => self.view_marriage_list(ui),
                        View::Assistant => self.view_assistant(ui),
                        View::Search => self.view_search(ui),
                        View::Author => self.view_author(ui),
                        View::Quiz => self.view_quiz(ui),
                        View::Gallery => self.view_gallery(ui),
                        View::StatsChart => self.view_stats_chart(ui),
                        View::PersonList => self.view_person_list(ui),
                        View::EventList => self.view_event_list(ui),
                        View::FactList => self.view_fact_list(ui),
                        View::PlaceList => self.view_place_list(ui),
                        View::SourceList => self.view_source_list(ui),
                        View::TodoList => self.view_todo_list(ui),
                        View::TagList => self.view_tag_list(ui),
                        View::Analysis => self.view_analysis(ui),
                        View::EventReport => self.view_event_report(ui),
                        View::RelativesReport => self.view_relatives_report(ui),
                        View::TimelineReport => self.view_timeline_report(ui),
                        View::TodayReport => self.view_today_report(ui),
                        View::StatusReport => self.view_status_report(ui),
                        View::Book => self.view_book(ui),
                        View::Website => self.view_website(ui),
                        View::GrampsWeb => self.view_grampsweb(ui),
                        _ => {}
                    });
            }
        }
    }

    fn toast_ui(&mut self, ui: &mut Ui) {
        let now = ui.input(|i| i.time);
        if let Some((msg, t, ok)) = self.toast.clone() {
            let t = if t.is_nan() {
                self.toast = Some((msg.clone(), now, ok));
                now
            } else {
                t
            };
            let age = now - t;
            if age > 4.5 {
                self.toast = None;
                return;
            }
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
            let screen = ui.ctx().content_rect();
            let font = regular(13.0);
            let g =
                ui.painter()
                    .layout(msg.clone(), font, TEXT, (screen.width() - 60.0).min(520.0));
            let size = g.size() + vec2(44.0, 20.0);
            let rect = egui::Rect::from_center_size(
                pos2(screen.center().x, screen.max.y - 40.0 - size.y / 2.0),
                size,
            );
            let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("toast"));
            let p = ui.ctx().layer_painter(layer);
            let a = ((4.5 - age) * 3.0).clamp(0.0, 1.0) as f32;
            p.rect(
                rect.translate(vec2(0.0, 2.0)),
                CornerRadius::same(12),
                Color32::from_black_alpha((25.0 * a) as u8),
                Stroke::NONE,
                egui::StrokeKind::Inside,
            );
            p.rect(
                rect,
                CornerRadius::same(12),
                Color32::WHITE.gamma_multiply(a),
                Stroke::new(1.0, Color32::from_black_alpha((25.0 * a) as u8)),
                egui::StrokeKind::Inside,
            );
            p.text(
                rect.left_center() + vec2(14.0, 0.0),
                Align2::LEFT_CENTER,
                if ok {
                    ic::CHECK_CIRCLE
                } else {
                    ic::WARNING_CIRCLE
                },
                regular(15.0),
                (if ok { GREEN } else { RED }).gamma_multiply(a),
            );
            p.galley(rect.min + vec2(34.0, 10.0), g, TEXT.gamma_multiply(a));
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        self.onboarding_ui(ctx);
        if let Some(h) = self.confirm_delete.clone() {
            let name = self.db.name_of(&h);
            let mut close = false;
            egui::Modal::new(egui::Id::new("confirm_delete")).show(ctx, |ui| {
                ui.set_width(320.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(ic::WARNING).size(30.0).color(ORANGE));
                    ui.label(RichText::new(crate::tf!("„{}“ löschen?", name)).font(semibold(14.0)));
                    ui.label(RichText::new(crate::i18n::tr("Die Person und ihre eigenen Ereignisse werden entfernt. Mit ⌘Z rückgängig machbar.")).color(TEXT_2).size(12.0));
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.add_space(60.0);
                        if widgets::pill(ui, crate::i18n::tr("Abbrechen"), false).clicked() {
                            close = true;
                        }
                        if widgets::pill(ui, crate::i18n::tr("Löschen"), true).clicked() {
                            self.snapshot();
                            self.db.delete_person(&h);
                            self.after_db_change();
                            close = true;
                            self.notify(crate::tf!("„{}“ gelöscht", name), true);
                        }
                    });
                });
            });
            if close {
                self.confirm_delete = None;
            }
        }
        if self.confirm_new {
            let mut close = false;
            egui::Modal::new(egui::Id::new("confirm_new")).show(ctx, |ui| {
                ui.set_width(340.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new(ic::FILE_PLUS).size(30.0).color(ACCENT));
                    ui.label(RichText::new(crate::i18n::tr("Neuen, leeren Stammbaum beginnen?")).font(semibold(14.0)));
                    ui.label(RichText::new(crate::i18n::tr("Der aktuelle Stammbaum wird ersetzt. Sichere ihn vorher, wenn du ihn behalten möchtest.")).color(TEXT_2).size(12.0));
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.add_space(40.0);
                        if widgets::pill(ui, crate::i18n::tr("Abbrechen"), false).clicked() {
                            close = true;
                        }
                        if widgets::pill(ui, crate::i18n::tr("Erst sichern"), false).clicked() {
                            self.save_document(false);
                        }
                        if widgets::pill(ui, crate::i18n::tr("Neu"), true).clicked() {
                            self.new_empty();
                            close = true;
                        }
                    });
                });
            });
            if close {
                self.confirm_new = false;
            }
        }
    }
}

/// Sidebar background tinted with the area colour (blue, teal, green, orange, pink, purple).
pub fn sidebar_tint(c: Color32) -> Color32 {
    let l = widgets::lighten(c, 0.80);
    let b = SIDEBAR_BG;
    Color32::from_rgb(((l.r() as u16 + b.r() as u16 * 2) / 3) as u8, ((l.g() as u16 + b.g() as u16 * 2) / 3) as u8, ((l.b() as u16 + b.b() as u16 * 2) / 3) as u8)
}

pub fn small_icon(ui: &mut Ui, icon: &str, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(28.0, 26.0), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), Color32::from_black_alpha(14));
    }
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        icon,
        regular(16.0),
        TEXT_2,
    );
    resp.on_hover_text(tip)
}

impl eframe::App for KintreeApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.frame_ui(ui);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.save_to(storage);
    }

    fn auto_save_interval(&self) -> std::time::Duration {
        std::time::Duration::from_secs(10)
    }
}

impl KintreeApp {
    /// One frame of the whole window (used by eframe and by the CPU fallback renderer).
    pub fn frame_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        // incoming files
        let files: Vec<(String, Vec<u8>)> = std::mem::take(&mut *self.inbox.lock().unwrap());
        for (name, bytes) in files {
            self.load_bytes(&name, &bytes);
        }
        {
            let dropped = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));
            if let Some(path) = dropped {
                self.load_path(&path);
            }
            let picked = platform::take_picked();
            if let Some(path) = picked {
                self.load_path(&path);
            }
            #[cfg(target_os = "macos")]
            if let Some(path) = crate::mac_open::take() {
                self.load_path(&path);
            }
        }
        #[cfg(target_os = "macos")]
        self.menu_actions(&ctx);
        if let Some(bytes) = self.gw.pump(&ctx) {
            let name = format!(
                "Gramps Web ({})",
                self.gw
                    .settings
                    .url
                    .trim()
                    .trim_start_matches("https://")
                    .trim_start_matches("http://")
            );
            self.load_bytes(&name, &bytes);
        }
        self.shortcuts(&ctx);

        let width = ui.available_width();
        let was_compact = self.compact;
        self.compact = width < 760.0;
        if was_compact && !self.compact {
            self.compact_detail = false;
        }

        // sidebar (full height, macOS style)
        if !self.compact || self.show_sidebar {
            let w = if self.compact {
                (width * 0.82).min(290.0)
            } else {
                232.0
            };
            egui::Panel::left("sidebar")
                .resizable(false)
                .exact_size(w)
                .show_separator_line(true)
                .frame(Frame::new().fill(sidebar_tint(self.mode.color())).inner_margin(Margin {
                    left: 12,
                    right: 12,
                    top: 0,
                    bottom: 8,
                }))
                .show(ui, |ui| self.sidebar(ui));
        }
        egui::Panel::top("toolbar")
            .exact_size(if cfg!(target_os = "macos") {
                52.0
            } else {
                46.0
            })
            .show_separator_line(true)
            .frame(Frame::new().fill(TOOLBAR_BG))
            .show(ui, |ui| self.toolbar(ui));

        let wants_inspector = self.view.has_inspector() && !matches!(self.sel, Sel::None);
        if !self.compact && self.show_inspector && wants_inspector {
            egui::Panel::right("inspector")
                .resizable(true)
                .default_size(310.0)
                .size_range(260.0..=460.0)
                .frame(
                    Frame::new()
                        .fill(INSPECTOR_BG)
                        .inner_margin(Margin::same(10)),
                )
                .show(ui, |ui| self.inspector(ui));
        }
        egui::CentralPanel::no_frame().show(ui, |ui| {
            let r = ui.max_rect();
            ui.painter().rect_filled(r, 0.0, WINDOW_BG);
            if self.compact && self.compact_detail && !matches!(self.sel, Sel::None) {
                Frame::new()
                    .fill(INSPECTOR_BG)
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_min_size(ui.available_size());
                        self.inspector(ui)
                    });
            } else {
                self.central(ui);
            }
        });
        self.toast_ui(ui);
        self.dialogs(&ctx);
    }

    pub fn save_to(&mut self, storage: &mut dyn eframe::Storage) {
        let p = Persisted {
            db_gz_b64: platform::b64_encode(&gramps_xml::export_gz(&self.db)),
            file_name: self.file_name.clone(),
            gramps_web: self.gw.settings.clone(),
            tree_3d: Some(self.tree.iso),
            onboarded: self.onboarded,
            lang: Some(crate::i18n::lang()),
            path: self.db.path.clone(),
        };
        eframe::set_value(storage, "kintree", &p);
    }

}
