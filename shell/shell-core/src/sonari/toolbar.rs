//! What the toolbar of the tabs on top has: which buttons show, and in what order they are. The
//! switches older than this (Home, Favorites and the shield) stay where they are in the settings:
//! `SonariSettings::shows` and `show` ask and turn whichever it is.

use serde::{Deserialize, Serialize};

use super::settings::SonariSettings;

/// More than there will ever be: a file made by hand does not grow without end.
const MOST: usize = 100;

/// What can be on the toolbar, in its usual order. The page's menu is always its last, and has all
/// that is not there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    /// Always the first: it goes onto the sidebar as that opens.
    Sidebar,
    Back,
    Forward,
    Reload,
    Home,
    /// Never hidden.
    Address,
    Privacy,
    Extensions,
    Favorites,
    Share,
    /// Hidden, it still comes while a file does.
    Downloads,
    /// The list of all tabs, at the end of their row and not among these.
    Tabs,
}

impl Item {
    pub const ALL: [Self; 12] = [
        Self::Sidebar,
        Self::Back,
        Self::Forward,
        Self::Reload,
        Self::Home,
        Self::Address,
        Self::Privacy,
        Self::Extensions,
        Self::Favorites,
        Self::Share,
        Self::Downloads,
        Self::Tabs,
    ];

    /// Its name in the settings' file.
    const fn id(self) -> &'static str {
        match self {
            Self::Sidebar => "sidebar",
            Self::Back => "back",
            Self::Forward => "forward",
            Self::Reload => "reload",
            Self::Home => "home",
            Self::Address => "address",
            Self::Privacy => "privacy",
            Self::Extensions => "extensions",
            Self::Favorites => "favorites",
            Self::Share => "share",
            Self::Downloads => "downloads",
            Self::Tabs => "tabs",
        }
    }

    fn of(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|item| item.id() == id)
    }
}

/// Which buttons a person starts from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Usual,
    /// Back, Forward and Reload, the address and the extensions.
    Minimal,
}

impl Preset {
    pub const ALL: [Self; 2] = [Self::Usual, Self::Minimal];

    const fn has(self, item: Item) -> bool {
        match self {
            Self::Usual => !matches!(item, Item::Home),
            Self::Minimal => matches!(item, Item::Back | Item::Forward | Item::Reload | Item::Address | Item::Extensions),
        }
    }
}

/// How it looks, each of these off being the usual.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Looks {
    /// The address field is in the middle and no wider than an address is, not all there is.
    pub centred: bool,
    /// It and the row of tabs are lower, which leaves the page more.
    pub low: bool,
    /// The signs have all their ink, not the quiet of the usual ones.
    pub clear: bool,
    /// The tab in front has its × without the pointer on it.
    pub cross: bool,
}

/// What the settings' file has of it. Names and not kinds: one this version does not know is kept
/// for the version that does, and nothing written wrong here loses the other settings.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "serde_json::Value")]
pub struct Toolbar {
    order: Vec<String>,
    hidden: Vec<String>,
    pub looks: Looks,
}

impl From<serde_json::Value> for Toolbar {
    fn from(file: serde_json::Value) -> Self {
        let names = |key: &str| {
            let list = file.get(key).and_then(serde_json::Value::as_array);
            list.into_iter().flatten().filter_map(|name| name.as_str().map(str::to_string)).collect()
        };
        let on = |key: &str| file.get("looks").and_then(|looks| looks.get(key)).and_then(serde_json::Value::as_bool).unwrap_or(false);
        let looks = Looks { centred: on("centred"), low: on("low"), clear: on("clear"), cross: on("cross") };
        Self { order: names("order"), hidden: names("hidden"), looks }
    }
}

impl Toolbar {
    /// Everything there is, in the order it was left in. What that does not say goes after what is
    /// usually before it.
    pub fn order(&self) -> Vec<Item> {
        let mut order: Vec<Item> = Vec::with_capacity(Item::ALL.len());
        for item in self.order.iter().filter_map(|id| Item::of(id)) {
            if !order.contains(&item) {
                order.push(item);
            }
        }
        order.retain(|&item| item != Item::Sidebar);
        order.insert(0, Item::Sidebar);
        for pair in Item::ALL.windows(2) {
            if !order.contains(&pair[1]) {
                let before = order.iter().position(|&item| item == pair[0]).map_or(0, |at| at + 1);
                order.insert(before, pair[1]);
            }
        }
        order
    }

    /// Puts `item` right after `before`, or before all the others. The sidebar's button is always the
    /// first, and the list of the tabs is not in this row.
    pub fn place(&mut self, item: Item, before: Option<Item>) {
        if matches!(item, Item::Sidebar | Item::Tabs) || before == Some(item) {
            return;
        }
        let mut order = self.order();
        order.retain(|&other| other != item);
        let at = before.and_then(|before| order.iter().position(|&other| other == before)).map_or(0, |at| at + 1);
        order.insert(at, item);
        // Those of another version stay for it.
        let others = std::mem::take(&mut self.order).into_iter().filter(|id| Item::of(id).is_none());
        self.order = order.into_iter().map(|item| item.id().to_string()).chain(others).collect();
    }

    pub fn sanitize(&mut self) {
        for list in [&mut self.order, &mut self.hidden] {
            let mut seen = std::collections::HashSet::new();
            list.retain(|id| !id.is_empty() && seen.insert(id.clone()));
            list.truncate(MOST);
        }
    }
}

impl SonariSettings {
    /// Whether `item` is on the toolbar.
    pub fn shows(&self, item: Item) -> bool {
        match item {
            Item::Address => true,
            Item::Home => self.show_home_button,
            Item::Favorites => self.favorites_button,
            Item::Privacy => self.privacy_button,
            _ => !self.toolbar.hidden.iter().any(|id| id == item.id()),
        }
    }

    /// Puts `item` on the toolbar, or takes it off. The address stays.
    pub fn show(&mut self, item: Item, on: bool) {
        match item {
            Item::Address => {}
            Item::Home => self.show_home_button = on,
            Item::Favorites => self.favorites_button = on,
            Item::Privacy => self.privacy_button = on,
            _ => {
                self.toolbar.hidden.retain(|id| id != item.id());
                if !on {
                    self.toolbar.hidden.push(item.id().to_string());
                }
            }
        }
    }

    /// Which buttons to start from it has now, when it is one of those.
    pub fn preset(&self) -> Option<Preset> {
        // With the usual ones in an order of the user's own it is the user's own.
        let usual = self.toolbar.order() == Item::ALL;
        Preset::ALL.into_iter().find(|&preset| (usual || preset != Preset::Usual) && Item::ALL.into_iter().all(|item| self.shows(item) == preset.has(item)))
    }

    /// Shows the buttons of `preset`, and only those: where they are, or for the usual ones where
    /// they usually are.
    pub fn wear(&mut self, preset: Preset) {
        if preset == Preset::Usual {
            self.toolbar.order.clear();
        }
        for item in Item::ALL {
            self.show(item, preset.has(item));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(json: &str) -> SonariSettings {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn a_button_goes_where_it_is_put_and_usual_puts_all_back() {
        let mut set = read(r#"{"toolbar":{"order":["later"]}}"#);
        set.toolbar.place(Item::Reload, Some(Item::Share));
        let order = set.toolbar.order();
        let at = |item: Item| order.iter().position(|&other| other == item).unwrap();
        assert_eq!(at(Item::Reload), at(Item::Share) + 1);
        assert_eq!(order.len(), Item::ALL.len());
        assert!(set.toolbar.order.contains(&"later".to_string()), "another version's stays");
        assert_eq!(set.preset(), None);
        set.toolbar.place(Item::Downloads, None);
        assert_eq!(set.toolbar.order()[..2], [Item::Sidebar, Item::Downloads], "nothing is before the sidebar's");
        let before = set.toolbar.clone();
        set.toolbar.place(Item::Sidebar, Some(Item::Share));
        set.toolbar.place(Item::Share, Some(Item::Share));
        assert_eq!(set.toolbar, before);
        set.wear(Preset::Usual);
        assert_eq!((set.toolbar.order(), set.preset()), (Item::ALL.to_vec(), Some(Preset::Usual)));
    }

    #[test]
    fn nothing_said_is_the_usual_toolbar() {
        let set = read("{}");
        assert_eq!(set.toolbar, Toolbar::default());
        assert_eq!(set.toolbar.order(), Item::ALL);
        assert_eq!(set.preset(), Some(Preset::Usual));
        assert!(!set.shows(Item::Home) && set.shows(Item::Share));
    }

    #[test]
    fn the_older_switches_are_the_truth_for_their_buttons() {
        let mut set = read(r#"{"show_home_button":true,"favorites_button":false,"privacy_button":false,"toolbar":{"hidden":["home","address"]}}"#);
        assert!(set.shows(Item::Home) && !set.shows(Item::Favorites) && !set.shows(Item::Privacy));
        assert!(set.shows(Item::Address), "it is never hidden");
        set.show(Item::Favorites, true);
        set.show(Item::Address, false);
        assert!(set.favorites_button && set.shows(Item::Address));
    }

    #[test]
    fn what_is_wrong_in_the_file_loses_nothing_else() {
        for wrong in ["7", "null", "[]", r#""x""#, r#"{"order":3,"hidden":{}}"#, r#"{"order":[1,null,["back"]]}"#] {
            let set = read(&format!(r#"{{"javascript":false,"toolbar":{wrong}}}"#));
            assert!(!set.javascript, "{wrong}");
            assert_eq!(set.toolbar.order(), Item::ALL, "{wrong}");
        }
        let half = read(r#"{"toolbar":{"order":"no","hidden":[5,"share"]}}"#);
        assert!(!half.shows(Item::Share), "what is right of it is kept");
        for wrong in ["7", "[]", r#"{"centred":"yes","low":true}"#] {
            let looks = read(&format!(r#"{{"toolbar":{{"hidden":["share"],"looks":{wrong}}}}}"#)).toolbar.looks;
            assert_eq!(looks, Looks { low: wrong.len() > 2, ..Default::default() }, "{wrong}");
        }
    }

    #[test]
    fn a_name_of_another_version_stays_in_the_file() {
        let mut set = read(r#"{"toolbar":{"order":["later","share","share","back",""],"hidden":["later","later"]}}"#);
        set.sanitize();
        let kept = serde_json::to_string(&set.toolbar).unwrap();
        assert_eq!(kept, r#"{"order":["later","share","back"],"hidden":["later"],"looks":{"centred":false,"low":false,"clear":false,"cross":false}}"#);
        set.toolbar.order = (0..5000).map(|n| n.to_string()).collect();
        set.sanitize();
        assert_eq!(set.toolbar.order.len(), MOST);
        assert_eq!(set.toolbar.order(), Item::ALL);
    }

    #[test]
    fn what_the_order_does_not_say_goes_after_what_is_before_it() {
        let set = read(r#"{"toolbar":{"order":["reload","sidebar","address","back"]}}"#);
        use Item::*;
        assert_eq!(set.toolbar.order(), [Sidebar, Reload, Home, Address, Privacy, Extensions, Favorites, Share, Downloads, Tabs, Back, Forward]);
    }

    #[test]
    fn a_preset_chooses_the_buttons_and_the_usual_one_their_order() {
        let mut set = read(r#"{"toolbar":{"order":["share","back"]}}"#);
        let order = set.toolbar.order();
        set.wear(Preset::Minimal);
        assert_eq!((set.preset(), set.toolbar.order()), (Some(Preset::Minimal), order));
        let shown: Vec<Item> = Item::ALL.into_iter().filter(|&item| set.shows(item)).collect();
        assert_eq!(shown, [Item::Back, Item::Forward, Item::Reload, Item::Address, Item::Extensions]);
        set.toolbar.looks.centred = true;
        assert_eq!(set.preset(), Some(Preset::Minimal), "its looks are something else");
        set.show(Item::Home, true);
        assert_eq!(set.preset(), None);
        set.wear(Preset::Usual);
        assert_eq!((set.preset(), set.toolbar.order()), (Some(Preset::Usual), Item::ALL.to_vec()));
        let kept: SonariSettings = serde_json::from_str(&serde_json::to_string(&set).unwrap()).unwrap();
        assert_eq!(kept, set);
    }
}
