use super::*;

impl Window {
    fn palette(&self) -> &'static theme::Palette {
        theme::palette(self.ctx.theme() == egui::Theme::Dark)
    }

    fn highlighted_colors(&self) -> Vec<Color32> {
        let hit = theme::filter_hit(self.palette());
        self.galleys
            .iter()
            .flat_map(|galley| &galley.job.sections)
            .filter(|s| s.format.background == hit)
            .map(|s| s.format.color)
            .collect()
    }

    fn highlighted_with_rects(&self) -> Vec<(String, egui::Rect)> {
        let hit = theme::filter_hit(self.palette());
        std::iter::zip(&self.galleys, &self.texts)
            .flat_map(|(galley, (_, rect))| {
                galley
                    .job
                    .sections
                    .iter()
                    .filter(|s| s.format.background == hit)
                    .map(|s| {
                        let range = s.byte_range.start.0..s.byte_range.end.0;
                        (galley.job.text[range].to_owned(), *rect)
                    })
            })
            .collect()
    }

    fn highlighted(&self) -> Vec<String> {
        self.highlighted_with_rects()
            .into_iter()
            .map(|(text, _)| text)
            .collect()
    }

    fn highlighted_in_top_bar(&self) -> Vec<String> {
        self.highlighted_with_rects()
            .into_iter()
            .filter(|(_, rect)| rect.top() < TOP_BAR)
            .map(|(text, _)| text)
            .collect()
    }

    fn marked_steps(&self) -> Vec<&str> {
        self.fills
            .iter()
            .filter(|(fill, rect)| {
                *fill == self.palette().accent && rect.height() == theme::STEP_HIT_HEIGHT
            })
            .map(|(_, mark)| {
                let above = |rect: &egui::Rect| {
                    mark.x_range().contains(rect.center().x)
                        && (0.0..theme::STEP_MIN.y).contains(&(mark.top() - rect.bottom()))
                };
                let step = self.texts.iter().find(|(_, rect)| above(rect));
                step.expect("a step above the mark").0.as_str()
            })
            .collect()
    }

    fn scroll_up_over(&mut self, text: &str) {
        let pos = self.rect_of(text).center();
        self.frame(vec![egui::Event::PointerMoved(pos)], false);
        self.frame(
            vec![egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, 3_000.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: Modifiers::NONE,
            }],
            false,
        );
        for _ in 0..60 {
            self.frame(vec![], false);
        }
    }
}

fn long_body(hit: &str) -> String {
    let paragraph = |n| match n {
        50 | 55 => format!("Paragraph {n} with {hit}"),
        _ => format!("Paragraph {n}"),
    };
    (0..60).map(paragraph).collect::<Vec<_>>().join("\n\n")
}

#[test]
fn a_hit_in_a_header_is_highlighted_on_every_page() {
    let desk = Desk::default();
    let _agent = ask(&desk);
    let round = desk.current().unwrap().id;
    let mut window = Window::new(desk.clone());
    window.filter("BASE");
    assert_eq!(window.highlighted_in_top_bar(), ["base"]);
    assert_eq!(window.highlighted(), ["base", "base"], "header, question");

    desk.review();
    window.settle();
    assert!(window.shows("Review your answers"));
    assert_eq!(window.highlighted(), ["base", "base"]);

    desk.submit();
    desk.select(&round);
    window.settle();
    assert!(window.shows("Awaiting Pickup"));
    assert_eq!(window.highlighted(), ["base", "base"]);

    window.press(Key::Escape);
    assert!(window.highlighted().is_empty());
}

#[test]
fn hits_in_a_body_are_highlighted_until_the_filter_is_cleared() {
    let body = "# Caching plan\n\nUse *Redis* or `redis-cli`, see [docs](https://redis.io).\n\n\
                - cache keys\n\n| Store |\n|---|\n| Redis |\n\n```\nredis start\n```";
    for mut window in question_page_and_history_with_body(body) {
        window.size = [1100.0, 1400.0];
        window.settle();
        assert!(window.highlighted().is_empty());
        window.filter("rediS cach");
        assert_eq!(
            window.highlighted(),
            ["Cach", "Redis", "redis", "cach", "Redis", "redis"]
        );

        window.press(Key::Escape);
        assert!(window.highlighted().is_empty());
    }
}

#[test]
fn a_hit_in_faint_text_has_the_text_color_in_both_themes() {
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        for body in ["```sql\n-- needle\n```", "> A needle"] {
            for mut window in question_page_and_history_with_body(body) {
                window.ctx.set_theme(theme);
                window.filter("needle");
                assert_eq!(window.highlighted_colors(), [window.palette().text]);
            }
        }
        let desk = Desk::default();
        let _agent = ask(&desk);
        desk.toggle_option(0);
        desk.set_note("a needle");
        desk.review();
        let mut window = Window::new(desk);
        window.ctx.set_theme(theme);
        window.filter("needle");
        assert_eq!(window.highlighted_colors(), [window.palette().text], "Note");
    }
}

#[test]
fn a_dotted_capital_i_is_highlighted_in_a_body_like_elsewhere() {
    for (filter, hit) in [("İSTANBUL", "İstanbul"), ("ali", "ALİ")] {
        for mut window in question_page_and_history_with_body("İstanbul, ALİ") {
            window.filter(filter);
            assert_eq!(window.highlighted(), [hit]);
        }
    }
}

#[test]
fn the_searched_body_is_dropped_with_its_round() {
    let desk = Desk::default();
    let _agent = ask_question(
        &desk,
        serde_json::json!({ "question": "Q?", "header": "H", "body": "needle" }),
    );
    let round = desk.current().unwrap();
    let mut window = Window::new(desk.clone());
    window.filter("needle");
    let id = body_id(&round, 0);
    assert_eq!(window.app.markdown.search_ranges(&id).len(), 1);

    desk.delete(&round.id);
    window.settle();
    assert!(window.app.markdown.search_ranges(&id).is_empty());
}

#[test]
fn of_overlapping_terms_the_longest_is_highlighted_in_a_body() {
    for mut window in question_page_and_history_with_body("A database.") {
        window.filter("data database");
        assert_eq!(window.highlighted(), ["database"]);
    }
}

#[test]
fn special_characters_in_the_filter_are_taken_literally_in_a_body() {
    for (filter, hits) in [
        ("c++", vec!["C++"]),
        ("(", vec!["("]),
        ("a.b", vec!["a.b"]),
        ("a|x", vec!["a|x"]),
        ("\\d", vec!["\\d"]),
        ("[", vec![]),
    ] {
        let body = "```\nC++ (or cc) a.b acb a|x \\d 5\n```";
        for mut window in question_page_and_history_with_body(body) {
            window.filter(filter);
            assert_eq!(window.highlighted(), hits, "{filter}");
        }
    }
}

#[test]
fn a_long_body_scrolls_to_its_first_hit_once() {
    let desk = Desk::default();
    let question = |text: &str| serde_json::json!({ "question": text, "header": "H", "body": long_body("needle or thread") });
    let _agent = ask_round(
        &desk,
        serde_json::json!({ "ticket": "t", "questions": [question("One?"), question("Two?")] }),
    );
    let mut window = Window::new(desk.clone());
    let at_top = |window: &Window| window.texts.iter().any(|(text, _)| text == "Paragraph 0");
    let at_first_hit = |window: &Window| window.shows("Paragraph 50 with");
    assert!(at_top(&window));

    window.filter("needle");
    window.finish_animations();
    assert!(at_first_hit(&window));

    window.scroll_up_over("Paragraph 50 with needle or thread");
    assert!(at_top(&window));

    desk.go_to(1);
    window.finish_animations();
    assert!(window.shows("Two?") && at_first_hit(&window));

    desk.go_to(0);
    window.finish_animations();
    assert!(window.shows("One?") && at_first_hit(&window));

    window.scroll_up_over("Paragraph 50 with needle or thread");
    window.focus(filter_id());
    window.press(Key::Escape);
    window.finish_animations();
    assert!(at_top(&window), "clearing the filter does not scroll");

    window.filter("thread");
    window.finish_animations();
    assert!(at_first_hit(&window));
}

#[test]
fn a_body_scrolls_to_its_hit_again_after_another_page() {
    let desk = Desk::default();
    let _agent = ask_round(
        &desk,
        serde_json::json!({ "ticket": "t", "questions": [
            { "question": "One?", "header": "H", "body": long_body("needle") },
            { "question": "Two?", "header": "H" },
        ]}),
    );
    let mut window = Window::new(desk.clone());
    window.filter("needle");
    window.finish_animations();
    for leave in [|desk: &Desk| desk.go_to(1), |desk: &Desk| desk.review()] {
        window.scroll_up_over("Paragraph 50 with needle");
        assert!(!window.shows("with needle"));
        leave(&desk);
        window.settle();
        desk.go_to(0);
        window.finish_animations();
        assert!(window.shows("Paragraph 50 with needle"));
    }
}

#[test]
fn a_finished_round_does_not_scroll_to_a_hit() {
    let [_, mut window] = question_page_and_history_with_body(&long_body("needle"));
    let before = window.rect_of("Paragraph 0");
    window.filter("needle");
    window.finish_animations();
    assert_eq!(window.rect_of("Paragraph 0"), before);
}

#[test]
fn a_click_while_a_body_scrolls_to_a_hit_loads_no_image() {
    let image = format!("![Mock]({LOCAL_IMAGE})\n\n{}", long_body("needle"));
    let [mut window, _] = question_page_and_history_with_body(&image);
    window.time += 1.0;
    window.focus(filter_id());
    let button = window.rect_of("Load image").center();
    window.frame(vec![egui::Event::Text("needle".to_owned())], false);
    window.frame(vec![], false);
    window.frame(vec![egui::Event::PointerMoved(button)], false);
    for pressed in [true, false] {
        window.pointer_button(button, egui::PointerButton::Primary, pressed);
    }
    window.finish_animations();
    window.scroll_up_over("Paragraph 50 with needle");
    assert!(window.shows("Load image"));
}

#[test]
fn the_step_bar_marks_exactly_the_questions_with_a_hit() {
    let desk = Desk::default();
    let option = |label: &str, description: &str| {
        serde_json::json!({
            "label": label, "description": description, "preview": "needle in a preview"
        })
    };
    let _agent = ask_round(
        &desk,
        serde_json::json!({ "ticket": "t", "title": "Needle", "questions": [
            { "question": "Needle?", "header": "H" },
            { "question": "Q1?", "header": "Needle" },
            { "question": "Q2?", "header": "H", "body": "[x](https://needle.example)" },
            { "question": "Q3?", "header": "H", "options": [option("Needle", ""), option("B", "")] },
            { "question": "Q4?", "header": "H", "options": [option("A", "needle"), option("B", "")] },
            { "question": "Q5?", "header": "H" },
            { "question": "Q6?", "header": "H", "options": [option("A", ""), option("B", "")] },
        ]}),
    );
    desk.go_to(5);
    desk.set_note("a needle");
    desk.go_to(0);
    let mut window = Window::new(desk.clone());
    assert!(window.marked_steps().is_empty());

    window.filter("needle nomatch");
    assert_eq!(window.marked_steps(), ["1", "2", "3", "4", "5", "6"]);

    desk.review();
    window.settle();
    assert_eq!(window.marked_steps(), ["1", "2", "3", "4", "5", "6"]);

    window.focus(filter_id());
    window.press(Key::Escape);
    assert!(window.marked_steps().is_empty());
}

#[test]
fn a_body_full_of_hits_highlights_a_limited_number_of_them() {
    let body = format!("```\n{}\n```", "a ".repeat(MAX_HITS_IN_BODY + 500));
    let [mut window, _] = question_page_and_history_with_body(&body);
    window.filter("a");
    assert_eq!(window.highlighted().len(), MAX_HITS_IN_BODY);
}

#[test]
fn hits_next_to_each_other_in_a_body_are_highlighted_as_one() {
    for mut window in question_page_and_history_with_body("aaa b") {
        window.filter("a");
        assert_eq!(window.highlighted(), ["aaa"]);
    }
}

#[test]
fn a_hit_in_an_entity_longer_than_its_source_does_not_split_the_next_character() {
    for body in ["&nGt;é", "&nGt;`é`", "[&nGt;é](https://a.b)", "> &nGt;é"] {
        for mut window in question_page_and_history_with_body(body) {
            window.filter("\u{20d2}");
            assert_eq!(window.highlighted().concat(), "\u{20d2}", "{body}");
        }
    }
}
