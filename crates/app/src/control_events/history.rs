use super::*;
use crate::history_sync::{event_profile_folder, owners_of};

fn removal(state: &BrowserState, event: &engine::ServiceEvent) -> Option<Value> {
    if event.off_the_record {
        return None;
    }
    let changes = event.payload.get("changes")?.as_array()?;
    let mut all = false;
    let mut ranges = Vec::new();
    let mut seen = HashSet::new();
    let mut urls = Vec::new();
    for change in changes
        .iter()
        .filter(|change| change["kind"].as_str() == Some("deleted"))
    {
        if change["all"].as_bool() == Some(true) {
            all = true;
        } else if let Some(since) = change["since"].as_f64() {
            let before = change["before"].as_f64().map(|end| end as i64);
            ranges.push(json!({ "since": since as i64, "before": before }));
        } else if let Some(rows) = change["urls"].as_array() {
            for url in rows.iter().filter_map(Value::as_str) {
                if is_reported_url(url) && seen.insert(url) {
                    urls.push(shown_url(url));
                }
            }
        }
    }
    if !all && ranges.is_empty() && urls.is_empty() {
        return None;
    }
    let profiles: Vec<String> = owners_of(state, event_profile_folder(event))
        .iter()
        .map(ToString::to_string)
        .collect();
    (!profiles.is_empty()).then(|| {
        json!({
            "profiles": profiles,
            "all": all,
            "ranges": ranges,
            "count": urls.len(),
            "urls": urls,
        })
    })
}

impl AppCoordinator {
    pub(crate) fn note_history_removed(&self, event: &engine::ServiceEvent) {
        if !wanted("history.removed") {
            return;
        }
        if let Some(data) = removal(&self.store().snapshot(), event) {
            emit("history.removed", data);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::{BrowserEngine, EngineEvent, MockBrowserEngine, ServiceEvent};
    use state::ids::IdGen;

    fn deleted(changes: Value) -> ServiceEvent {
        ServiceEvent {
            topic: "history.changed".into(),
            profile: Some("Default".into()),
            off_the_record: false,
            payload: json!({ "changes": changes }),
        }
    }

    fn state() -> Arc<BrowserState> {
        crate::test_fixtures::fresh_store(IdGen::with_launch("history-removed")).snapshot()
    }

    #[test]
    fn removed_pages_are_named_once() {
        let state = state();
        let data = removal(
            &state,
            &deleted(json!([
                { "kind": "modified", "rows": [{ "u": "https://kept.test/" }] },
                { "kind": "deleted", "all": false, "urls": ["https://a.test/?q=1", "https://b.test/"] },
                { "kind": "deleted", "all": false, "urls": ["https://b.test/", "about:blank", null] }
            ])),
        );
        assert_eq!(
            data,
            Some(json!({
                "profiles": [state.profile_order[0].as_str()],
                "all": false,
                "ranges": [],
                "urls": ["https://a.test/?q=1", "https://b.test/"],
                "count": 2
            }))
        );
    }

    #[test]
    fn a_cleared_history_and_a_cleared_time_say_so_without_naming_pages() {
        let state = state();
        let all = removal(
            &state,
            &deleted(json!([{ "kind": "deleted", "all": true }])),
        );
        assert_eq!(all.expect("a wipe")["all"], true);
        let times = removal(
            &state,
            &deleted(json!([
                { "kind": "deleted", "since": 10.5, "before": 20.0 },
                { "kind": "deleted", "since": 30.0 }
            ])),
        )
        .expect("cleared times");
        assert_eq!(times["all"], false);
        assert_eq!(
            times["ranges"],
            json!([{ "since": 10, "before": 20 }, { "since": 30, "before": null }])
        );
        assert_eq!(times["count"], 0);
    }

    #[test]
    fn nothing_is_said_for_visits_private_windows_or_unknown_profiles() {
        let state = state();
        let page = json!([{ "kind": "deleted", "urls": ["https://a.test/"] }]);
        let visit = json!([{ "kind": "visit", "u": "https://a.test/" }]);
        assert_eq!(removal(&state, &deleted(visit)), None);
        let mut private = deleted(page.clone());
        private.off_the_record = true;
        assert_eq!(removal(&state, &private), None);
        let mut stranger = deleted(page);
        stranger.profile = Some("Profile 9".into());
        assert_eq!(removal(&state, &stranger), None);
    }

    #[test]
    fn a_page_removed_from_history_reaches_the_programs_that_asked() {
        let _scope = crate::control_scope::ControlScope::isolated();
        let engine = Arc::new(MockBrowserEngine::started());
        let app = AppCoordinator::new(
            Arc::new(crate::test_fixtures::fresh_store(IdGen::with_launch(
                "history-event",
            ))),
            engine.clone() as Arc<dyn BrowserEngine>,
            Default::default(),
        );
        app.set_waker(|| {});
        app.start();
        let listen = |connection: u64, params: Value| {
            let buffer = Arc::new(Mutex::new(Vec::new()));
            let writer: Writer = Arc::new(Mutex::new(Box::new(super::super::tests::Lines(
                buffer.clone(),
            ))));
            connected(connection, writer);
            app.control_subscribe(connection, &params)
                .expect("subscribed");
            buffer
        };
        let short = listen(7_200_001, json!({ "events": ["history.removed"] }));
        let full = listen(
            7_200_002,
            json!({ "events": ["history.removed"], "fullUrls": true }),
        );
        let other = listen(7_200_003, json!({ "events": ["tab.opened"] }));
        engine.emit(EngineEvent::Service(deleted(
            json!([{ "kind": "deleted", "urls": ["https://a.test/page?q=secret#part"] }]),
        )));
        let urls = |buffer| {
            let lines =
                super::super::tests::wait_for(buffer, &app, |lines: &[Value]| !lines.is_empty());
            assert_eq!(lines.len(), 1, "one event for one removal");
            assert_eq!(lines[0]["event"], "history.removed");
            lines[0]["data"]["urls"].clone()
        };
        assert_eq!(urls(&short), json!(["https://a.test/page"]));
        assert_eq!(urls(&full), json!(["https://a.test/page?q=secret#part"]));
        assert!(other.lock().is_empty());
        for connection in 7_200_001..=7_200_003 {
            closed(connection);
        }
    }
}
