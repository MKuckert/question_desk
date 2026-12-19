//! Wrapped text stays inside its panel. A Markdown body is laid out as one label per text run,
//! and a run that starts mid-row gets a leading indent; with epaint 0.37.0 a later row holding a
//! word with nowhere to break was drawn left of the panel by that indent
//! (<https://github.com/emilk/egui/issues/8968>, fixed in egui 0.38).

use eframe::egui::{
    self, Color32, FontId,
    epaint::text::{LayoutJob, TextFormat},
};

#[test]
fn indented_text_with_a_long_path_stays_inside_the_row() {
    let ctx = egui::Context::default();
    // No renderer here to upload the font atlas to, so drop the texture delta on purpose:
    // epaint 0.38 asserts that a `TexturesDelta` is handled or cleared before it drops.
    ctx.run_ui(Default::default(), |_| {})
        .textures_delta
        .clear();
    let text = ". Writable: objects, refs, logs, packed-refs*, and per-worktree \
        HEAD/index/ORIG_HEAD/AUTO_MERGE/COMMIT_EDITMSG/REBASE_HEAD/CHERRY_PICK_HEAD/\
        rebase-merge/rebase-apply/sequencer/logs (+locks). shizo deny for ";

    for indent in [0.0, 50.0, 200.0, 400.0, 600.0] {
        let mut job = LayoutJob::single_section(
            text.to_owned(),
            TextFormat::simple(FontId::proportional(14.0), Color32::WHITE),
        );
        job.wrap.max_width = 450.0;
        job.sections[0].leading_space = indent;
        let galley = ctx.fonts_mut(|fonts| fonts.layout_job(job));

        for row in &galley.rows {
            let left = row.pos.x + row.row.glyphs.first().map_or(0.0, |g| g.pos.x);
            assert!(
                left >= 0.0,
                "indent {indent}: a row starts at x = {left}, left of the panel"
            );
        }
    }
}
