//! The PDF viewer's place among a window's pages (`pdf/mod.rs` is the viewer itself).

use shell_core::sonari::pdf::{Look, Say};
use shell_core::sonari::settings::PdfViewer;

use super::*;
use crate::sonari::pdf::{self, Host, Viewer};

impl Web {
    /// Gives the new page `id` its viewer; `shows` says when the page there is it.
    pub(super) fn viewer_for(
        &self,
        id: u64,
        view: &ICoreWebView2,
        line: &Line,
        giver: Option<&Giver>,
        shows: Rc<Cell<bool>>,
    ) -> Option<Rc<Viewer>> {
        if id == SERVICE_PAGE || id == OVERLAY {
            return None;
        }
        let environment = self.environment.as_ref()?;
        let places = line.owner().links.profile.as_deref().map(|profile| crate::sonari::profile_work::own_file(profile, pdf::FILE));
        let (wants, looks, wakes) = (line.clone(), line.clone(), line.clone());
        let (giver, page) = (giver.cloned(), view.clone());
        let host = Host {
            // With no scripts there is no viewer.
            wanted: Box::new(move || wants.policy(|set| set.pdf_viewer == PdfViewer::Elsewhere && set.javascript)),
            look: Box::new(move || looks.owner().viewer_look.get()),
            wake: Box::new(move || wakes.owner().wake),
            stand_aside: Box::new(move || {
                if let Some(giver) = &giver {
                    giver.stand_aside(&page);
                }
            }),
            places,
        };
        Some(Viewer::attach(view, environment, shows, host))
    }

    fn viewer(&self, id: u64) -> Option<&Viewer> {
        self.page(id)?.pdf.as_deref()
    }

    /// Whether page `id` shows our PDF viewer.
    pub(in super::super) fn shows_pdf(&self, id: u64) -> bool {
        self.viewer(id).is_some_and(Viewer::shows)
    }

    /// Whether the viewer in page `id` has changes not saved.
    pub(in super::super) fn unsaved_pdf(&self, id: u64) -> bool {
        self.viewer(id).is_some_and(Viewer::is_dirty)
    }

    /// Says `say` to the viewer in page `id`.
    pub(in super::super) fn tell_pdf(&self, id: u64, say: Say) {
        if let Some(viewer) = self.viewer(id) {
            viewer.say(say);
        }
    }

    /// The window's theme and accent are these from now on, in the viewers too.
    pub(in super::super) fn set_viewer_look(&self, look: Look) {
        if self.viewer_look.replace(look) == look {
            return;
        }
        for viewer in self.pages.values().filter_map(|page| page.pdf.as_ref()) {
            viewer.say(Say::Theme(look));
        }
    }

    /// The Web Inspector of page `id` holds its responses its own way now, or is done with that.
    pub(super) fn lend_responses(&self, id: u64, lent: bool) {
        if let Some(viewer) = self.page(id).and_then(|page| page.pdf.as_ref()) {
            viewer.lend(lent);
        }
    }
}
