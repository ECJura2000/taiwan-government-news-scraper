use taiwan_government_news_lib::scraper::{
    adapters, catalog, filter, http::HttpClient, quality, transport::TransportPolicy,
};

#[tokio::test]
#[ignore = "requires live official public datastore network access"]
async fn official_public_fallback_returns_distinct_dated_news_with_full_text() {
    let source = catalog::find_source("環境部").unwrap();
    let route = source
        .routes
        .iter()
        .find(|route| route.id == "official-open-data")
        .unwrap();
    let policy = TransportPolicy::for_route(source, route);
    assert!(route.coverage_reduced);
    assert!(!policy.cache);
    let body = HttpClient::new()
        .unwrap()
        .fetch_text(&route.url, &policy)
        .await
        .unwrap();
    let records = adapters::parse_route_records(&source.name, route, &body).unwrap();
    let raw = records.len();
    let (items, _) = filter::apply(source, route, records);
    let result = quality::process(items);
    assert!(
        result.items.len() > 10,
        "distinct articles must survive their shared official dataset link"
    );
    assert!(result.items.iter().all(|item| !item.full_text.is_empty()
        && chrono::NaiveDate::parse_from_str(&item.date, "%Y-%m-%d").is_ok()));
    println!(
        "{}",
        serde_json::json!({"source":source.name,"route_id":route.id,"coverage_reduced":route.coverage_reduced,"raw_items":raw,"retained_items":result.items.len(),"invalid_count":result.invalid_count,"duplicates":result.duplicate_count,"latest_date":result.items.iter().map(|item| &item.date).max(),"oldest_date":result.items.iter().map(|item| &item.date).min(),"status":"success"})
    );
}

#[test]
fn ministry_list_uses_visible_title_and_roc_date() {
    let source = catalog::find_source("環境部").unwrap();
    let route = source
        .routes
        .iter()
        .find(|r| r.parser == "moenv-html")
        .unwrap();
    let body = r#"<div class="JQ_List"><ul class="list1">
        <li class="listI">
            <a class="clickBox" href="https://enews.moenv.gov.tw/moenv-news/zh-tw/News/14753">
                <span class="visually-hidden">另開視窗</span>
            </a>
            <div class="date"><span>115-12-22</span></div>
            <div class="title"><strong>環境部新聞測試</strong></div>
        </li>
    </ul></div>"#;
    let undated = body.replace("115-12-22", "");
    assert!(adapters::parse_route_records(&source.name, route, &undated).is_err());
    let records = adapters::parse_route_records(&source.name, route, body).unwrap();
    assert_eq!(records.len(), 1);
    let item = &records[0].item;
    assert_eq!(item.date, "2026-12-22");
    assert_eq!(item.title, "環境部新聞測試");
    assert_eq!(
        item.link,
        "https://enews.moenv.gov.tw/moenv-news/zh-tw/News/14753"
    );
}
