use super::html::{clean_text, parse_list_date};
use super::{NewsItem, ScraperError};
use regex::Regex;
use scraper::{ElementRef, Html, Selector};
use serde_json::Value;
use url::Url;

fn selector(value: &str) -> Selector {
    Selector::parse(value).expect("embedded selector must be valid")
}

fn resolve(base: &str, link: &str) -> String {
    Url::parse(base)
        .ok()
        .and_then(|base| base.join(link).ok())
        .map(|url| url.to_string())
        .unwrap_or_else(|| link.to_owned())
}

fn item(source: &str, date: chrono::NaiveDate, title: String, link: String) -> NewsItem {
    NewsItem {
        source: source.to_owned(),
        date: date.to_string(),
        department: source.to_owned(),
        title,
        link,
        category: String::new(),
        summary: String::new(),
        full_text: String::new(),
        date_source: "published".to_owned(),
    }
}

fn require_rows<'a>(
    source: &str,
    document: &'a Html,
    css: &str,
) -> Result<Vec<ElementRef<'a>>, ScraperError> {
    let rows: Vec<_> = document.select(&selector(css)).collect();
    if rows.is_empty() {
        Err(ScraperError::ParserRegression(format!(
            "{source} page does not contain {css}"
        )))
    } else {
        Ok(rows)
    }
}

pub fn parse_228_announcements(
    source: &str,
    body: &str,
    base: &str,
) -> Result<Vec<NewsItem>, ScraperError> {
    let document = Html::parse_document(body);
    let rows = require_rows(
        source,
        &document,
        "a[data-testid='linkElement'][aria-label][href]",
    )?;
    let dated_title = Regex::new(r"(?s)^(.+?)[/／]\s*(\d{4}-\d{1,2}-\d{1,2})\s*$")
        .expect("valid 228 announcement date regex");
    let mut items = Vec::new();
    for row in rows {
        let Some(label) = row.value().attr("aria-label") else {
            continue;
        };
        let Some(captures) = dated_title.captures(label) else {
            continue;
        };
        let Some(date) = parse_list_date(&captures[2]) else {
            continue;
        };
        let title = captures[1].replace('\0', "").trim().to_owned();
        let Some(link) = row.value().attr("href") else {
            continue;
        };
        if !title.is_empty() {
            let mut announcement = item(source, date, title, resolve(base, link));
            announcement.category = "機構公告".to_owned();
            items.push(announcement);
        }
    }
    Ok(items)
}

pub fn parse_mofa(source: &str, body: &str, base: &str) -> Result<Vec<NewsItem>, ScraperError> {
    let document = Html::parse_document(body);
    let rows = require_rows(source, &document, "table tbody tr")?;
    let link_selector = selector("a[href]");
    let mut items = Vec::new();
    for row in rows {
        let Some(date) = parse_list_date(&clean_text(row)) else {
            continue;
        };
        let Some(anchor) = row.select(&link_selector).next() else {
            continue;
        };
        let title = clean_text(anchor);
        let Some(link) = anchor.value().attr("href") else {
            continue;
        };
        if !title.is_empty() {
            items.push(item(source, date, title, resolve(base, link)));
        }
    }
    Ok(items)
}

pub fn parse_ocac(source: &str, body: &str, base: &str) -> Result<Vec<NewsItem>, ScraperError> {
    let document = Html::parse_document(body);
    let rows = require_rows(source, &document, "ul.text_list li")?;
    let link_selector = selector("a[href]");
    let date_regex = Regex::new(r"^(\d{4}/\d{1,2}/\d{1,2})\s*(.+)$").expect("valid regex");
    let mut items = Vec::new();
    for row in rows {
        let Some(anchor) = row.select(&link_selector).next() else {
            continue;
        };
        let text = clean_text(anchor);
        let Some(captures) = date_regex.captures(&text) else {
            continue;
        };
        let Some(date) = parse_list_date(captures.get(1).expect("date capture").as_str()) else {
            continue;
        };
        let title = captures.get(2).expect("title capture").as_str().trim();
        let Some(link) = anchor.value().attr("href") else {
            continue;
        };
        if !title.is_empty() {
            items.push(item(source, date, title.to_owned(), resolve(base, link)));
        }
    }
    Ok(items)
}

pub fn parse_aphia(source: &str, body: &str, base: &str) -> Result<Vec<NewsItem>, ScraperError> {
    let document = Html::parse_document(body);
    let rows = require_rows(
        source,
        &document,
        "a[href*='theme_data.php?theme=NewInfoListWS']",
    )?;
    let date_regex = Regex::new(r"^(\d{2,3}-\d{1,2}-\d{1,2})\s+(.+)$").expect("valid regex");
    let mut items = Vec::new();
    for anchor in rows {
        let text = clean_text(anchor);
        let Some(captures) = date_regex.captures(&text) else {
            continue;
        };
        let Some(date) = parse_list_date(captures.get(1).expect("date capture").as_str()) else {
            continue;
        };
        let Some(link) = anchor.value().attr("href") else {
            continue;
        };
        items.push(item(
            source,
            date,
            captures
                .get(2)
                .expect("title capture")
                .as_str()
                .trim()
                .to_owned(),
            resolve(base, link),
        ));
    }
    Ok(items)
}

fn labeled_value(text: &str, label: &str) -> String {
    let pattern = format!(r"{}\s*[:：]?\s*([^\s]+)", regex::escape(label));
    Regex::new(&pattern)
        .ok()
        .and_then(|regex| regex.captures(text))
        .and_then(|captures| captures.get(1))
        .map(|value| value.as_str().trim().to_owned())
        .unwrap_or_default()
}

fn labeled_date(text: &str, label: &str) -> Option<chrono::NaiveDate> {
    let pattern = format!(
        r"{}\s*[:：]?\s*(\d{{2,4}}[-/.]\d{{1,2}}[-/.]\d{{1,2}})",
        regex::escape(label)
    );
    Regex::new(&pattern)
        .ok()?
        .captures(text)?
        .get(1)
        .and_then(|value| parse_list_date(value.as_str()))
}

pub fn parse_motc(source: &str, body: &str, base: &str) -> Result<Vec<NewsItem>, ScraperError> {
    let document = Html::parse_document(body);
    let rows = require_rows(source, &document, "div.list_group div.list ul > li")?;
    let link_selector = selector("a[href]");
    let mut items = Vec::new();
    for row in rows {
        let Some(anchor) = row.select(&link_selector).next() else {
            continue;
        };
        let text = clean_text(anchor);
        let Some(date) = parse_list_date(&text) else {
            continue;
        };
        let title = anchor
            .value()
            .attr("title")
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| clean_text(anchor));
        let Some(link) = anchor.value().attr("href") else {
            continue;
        };
        let mut news = item(source, date, title, resolve(base, link));
        let department = labeled_value(&text, "發布單位");
        if !department.is_empty() && department != source {
            news.department = format!("{source}／{department}");
        }
        items.push(news);
    }
    Ok(items)
}

pub fn parse_labor_list(
    source: &str,
    body: &str,
    base: &str,
    title_css: &str,
) -> Result<Vec<NewsItem>, ScraperError> {
    let document = Html::parse_document(body);
    let rows = require_rows(source, &document, "div.item_listblock div.item_list2")?;
    let title_selector = selector(title_css);
    let data_selector = selector("div.data");
    let mut items = Vec::new();
    for row in rows {
        let Some(anchor) = row.select(&title_selector).next() else {
            continue;
        };
        let Some(data) = row.select(&data_selector).next() else {
            continue;
        };
        let metadata = clean_text(data);
        let Some(date) =
            labeled_date(&metadata, "發布日期").or_else(|| labeled_date(&metadata, "更新日期"))
        else {
            continue;
        };
        let Some(link) = anchor.value().attr("href") else {
            continue;
        };
        let mut news = item(source, date, clean_text(anchor), resolve(base, link));
        let department = labeled_value(&metadata, "發布單位");
        if !department.is_empty() && department != source {
            news.department = format!("{source}／{department}");
        }
        items.push(news);
    }
    Ok(items)
}

pub fn parse_cec(source: &str, body: &str, base: &str) -> Result<Vec<NewsItem>, ScraperError> {
    let document = Html::parse_document(body);
    let rows = require_rows(source, &document, "div.article-item")?;
    let date_regex = Regex::new(r"\b(\d{3}\.\d{2}\.\d{2})\b").expect("valid regex");
    let mut items = Vec::new();
    for row in rows {
        let text = clean_text(row);
        let Some(captures) = date_regex.captures(&text) else {
            continue;
        };
        let raw_date = captures.get(1).expect("date capture").as_str();
        let Some(date) = parse_list_date(raw_date) else {
            continue;
        };
        let title = text.replace(raw_date, "").trim().to_owned();
        if !title.is_empty() {
            items.push(item(source, date, title, base.to_owned()));
        }
    }
    Ok(items)
}

pub fn parse_cdc(source: &str, body: &str, base: &str) -> Result<Vec<NewsItem>, ScraperError> {
    let document = Html::parse_document(body);
    let rows = require_rows(source, &document, "a[href*='/Bulletin/Detail/']")?;
    let year_selector = selector(".icon-year");
    let day_selector = selector(".icon-date");
    let year_month = Regex::new(r"(\d{4})\s*-\s*(\d{1,2})").expect("valid regex");
    let mut items = Vec::new();
    for anchor in rows {
        let Some(year_node) = anchor.select(&year_selector).next() else {
            continue;
        };
        let Some(day_node) = anchor.select(&day_selector).next() else {
            continue;
        };
        let year_text = clean_text(year_node);
        let Some(parts) = year_month.captures(&year_text) else {
            continue;
        };
        let date_text = format!(
            "{}-{}-{}",
            parts.get(1).expect("year").as_str(),
            parts.get(2).expect("month").as_str(),
            clean_text(day_node)
        );
        let Some(date) = parse_list_date(&date_text) else {
            continue;
        };
        let title = anchor
            .value()
            .attr("title")
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| clean_text(anchor));
        let Some(link) = anchor.value().attr("href") else {
            continue;
        };
        items.push(item(source, date, title, resolve(base, link)));
    }
    Ok(items)
}

pub fn parse_cms_json(source: &str, body: &str) -> Result<Vec<NewsItem>, ScraperError> {
    let rows: Vec<Value> = serde_json::from_str(body)
        .map_err(|error| ScraperError::ParserRegression(error.to_string()))?;
    let mut items = Vec::new();
    for row in rows {
        let Some(date) = row["publish_up"].as_str().and_then(parse_list_date) else {
            continue;
        };
        let Some(title) = row["title"]
            .as_str()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        else {
            continue;
        };
        let id = row["id"]
            .as_str()
            .map(str::to_owned)
            .or_else(|| row["id"].as_u64().map(|value| value.to_string()))
            .unwrap_or_default();
        if id.is_empty() {
            continue;
        }
        let link = match source {
            "國家公園署" => format!("https://www.nps.gov.tw/ch/titlelist/parknews/{id}"),
            "國土管理署" => format!("https://www.nlma.gov.tw/ch/titlelist/news/{id}"),
            _ => {
                return Err(ScraperError::ParserRegression(
                    "unsupported CMS JSON source".into(),
                ))
            }
        };
        let mut news = item(source, date, title.to_owned(), link);
        if let Some(category) = row["jsh_titlelist_categories"]["title"]
            .as_str()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            news.category = category.to_owned();
        }
        if let Some(content) = row["content"].as_str() {
            let full_text = clean_text(Html::parse_fragment(content).root_element());
            if !full_text.is_empty() {
                news.summary = full_text.clone();
                news.full_text = full_text;
            }
        }
        if let Some(department) = row["jsh_unit"]["name"].as_str().map(str::trim) {
            if !department.is_empty() && !["內政部國家公園署", "國家公園署"].contains(&department)
            {
                news.department = format!("{source}／{department}");
            }
        }
        items.push(news);
    }
    Ok(items)
}

pub fn parse_thb_xml(source: &str, body: &str) -> Result<Vec<NewsItem>, ScraperError> {
    use quick_xml::{events::Event, Reader};
    let mut reader = Reader::from_str(body);
    let mut rows = Vec::new();
    let mut row = serde_json::Map::new();
    let mut field = String::new();
    let mut value = String::new();
    let mut has_root = false;
    let mut closed_root = false;
    let mut in_row = false;
    loop {
        match reader.read_event() {
            Ok(Event::Start(tag)) if tag.name().as_ref() == "Datas" => has_root = true,
            Ok(Event::End(tag)) if tag.name().as_ref() == "Datas" => closed_root = true,
            Ok(Event::Start(tag)) if tag.name().as_ref() == "Data" && has_root => {
                in_row = true;
                row.clear();
            }
            Ok(Event::Start(tag)) if in_row => {
                field = tag
                    .attributes()
                    .filter_map(Result::ok)
                    .find(|attr| attr.key.as_ref() == "name")
                    .map(|attr| attr.value.to_string())
                    .unwrap_or_default();
                value.clear();
            }
            Ok(Event::Text(text)) if in_row && !field.is_empty() => {
                value.push_str(&text.xml10_content())
            }
            Ok(Event::CData(text)) if in_row && !field.is_empty() => {
                value.push_str(&text.xml10_content())
            }
            Ok(Event::GeneralRef(reference)) if in_row && !field.is_empty() => {
                let encoded = format!("&{};", reference.xml10_content());
                value.push_str(
                    &quick_xml::escape::unescape(&encoded)
                        .map_err(|error| ScraperError::ParserRegression(error.to_string()))?,
                );
            }
            Ok(Event::End(tag)) if tag.name().as_ref() == "Data" && in_row => {
                if row
                    .get("公告日期")
                    .and_then(Value::as_str)
                    .and_then(parse_list_date)
                    .is_none()
                    || ["Title", "Source"].iter().any(|key| {
                        row.get(*key)
                            .and_then(Value::as_str)
                            .is_none_or(|text| text.trim().is_empty())
                    })
                {
                    return Err(ScraperError::ParserRegression(
                        "official XML row missing published date, title or article URL".into(),
                    ));
                }
                rows.push(Value::Object(std::mem::take(&mut row)));
                in_row = false;
            }
            Ok(Event::End(_)) if in_row && !field.is_empty() => {
                row.insert(
                    std::mem::take(&mut field),
                    Value::String(std::mem::take(&mut value)),
                );
            }
            Ok(Event::Eof) => break,
            Err(error) => return Err(ScraperError::ParserRegression(error.to_string())),
            _ => {}
        }
    }
    if !has_root || !closed_root || in_row {
        return Err(ScraperError::ParserRegression(
            "invalid official Datas XML document".into(),
        ));
    }
    let mut items = parse_thb_json(source, &Value::Array(rows).to_string())?;
    for item in &mut items {
        item.full_text = item.summary.clone();
    }
    Ok(items)
}

#[cfg(test)]
mod thb_xml_tests {
    #[test]
    fn official_xml_retains_published_dates_formal_links_and_full_text() {
        let items = super::parse_thb_xml(
            "公路局",
            include_str!("../../tests/fixtures/thb-official-news.xml"),
        )
        .unwrap();
        assert_eq!(items.len(), 50);
        assert_eq!(items[0].date, "2026-10-12");
        assert_eq!(items[49].date, "2026-10-05");
        assert_eq!(items[0].date_source, "published");
        assert_eq!(
            items[0].link,
            "https://www.thb.gov.tw/News_Content_table.aspx?n=12181&s=306887"
        );
        assert!(items[0].full_text.contains("苓雅監理站統計115年度第3季"));
        assert_eq!(items[0].full_text, items[0].summary);
        assert!(!items[0].full_text.contains("&lt;p"));
    }

    #[test]
    fn malformed_xml_or_missing_published_date_cannot_be_an_empty_week() {
        for body in [
            "<html>not XML data</html>",
            "<Datas><Data><Column_0 name=\"Title\">missing date</Column_0></Data></Datas>",
            "<Datas><Data>",
            "<Datas>",
        ] {
            assert!(super::parse_thb_xml("公路局", body).is_err());
        }
        assert!(super::parse_thb_xml("公路局", "<Datas></Datas>")
            .unwrap()
            .is_empty());
    }
}

pub fn parse_thb_json(source: &str, body: &str) -> Result<Vec<NewsItem>, ScraperError> {
    let rows: Vec<Value> = serde_json::from_str(body)
        .map_err(|error| ScraperError::ParserRegression(error.to_string()))?;
    let mut items = Vec::new();
    for row in rows {
        let Some(date) = row["公告日期"].as_str().and_then(parse_list_date) else {
            continue;
        };
        let Some(title) = row["Title"]
            .as_str()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        else {
            continue;
        };
        let Some(link) = row["Source"]
            .as_str()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        else {
            continue;
        };
        let mut news = item(source, date, title.to_owned(), link.to_owned());
        if let Some(department) = row["資料來源"]
            .as_str()
            .map(str::trim)
            .filter(|value| !value.is_empty() && *value != source)
        {
            news.department = format!("{source}／{department}");
        }
        if let Some(content) = row["內容"]
            .as_str()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            news.summary = clean_text(Html::parse_fragment(content).root_element());
        }
        items.push(news);
    }
    Ok(items)
}

pub fn parse_nics(source: &str, body: &str, base: &str) -> Result<Vec<NewsItem>, ScraperError> {
    let document = Html::parse_document(body);
    let script = document
        .select(&selector("script#__NEXT_DATA__"))
        .next()
        .ok_or_else(|| ScraperError::ParserRegression("missing __NEXT_DATA__".into()))?;
    let data: Value = serde_json::from_str(&script.text().collect::<String>())
        .map_err(|error| ScraperError::ParserRegression(error.to_string()))?;
    let rows = data["props"]["pageProps"]["data"]["content"][0]["data"]["item"]
        .as_array()
        .ok_or_else(|| ScraperError::ParserRegression("invalid NICS item array".into()))?;
    let mut items = Vec::new();
    for row in rows {
        let Some(date) = row["date"].as_str().and_then(parse_list_date) else {
            continue;
        };
        let Some(title) = row["label"]
            .as_str()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        else {
            continue;
        };
        let Some(link) = row["link"]
            .as_str()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        else {
            continue;
        };
        items.push(item(source, date, title.to_owned(), resolve(base, link)));
    }
    Ok(items)
}

pub fn parse_moea(source: &str, body: &str, base: &str) -> Result<Vec<NewsItem>, ScraperError> {
    let document = Html::parse_document(body);
    let rows = require_rows(source, &document, "#holderContent_grdNews tbody tr")?;
    let year_selector = selector("span.begin-date-yy");
    let month_selector = selector("span.begin-date-mm");
    let day_selector = selector("span.begin-date-dd");
    let link_selector = selector("a[href*='news_id=']");
    let department_selector = selector(".org-name");
    let digits = Regex::new(r"\d+").expect("valid regex");
    let mut items = Vec::new();
    for row in rows {
        let Some(year) = row.select(&year_selector).next().map(clean_text) else {
            continue;
        };
        let Some(month_text) = row.select(&month_selector).next().map(clean_text) else {
            continue;
        };
        let Some(day) = row.select(&day_selector).next().map(clean_text) else {
            continue;
        };
        let Some(month) = digits.find(&month_text).map(|value| value.as_str()) else {
            continue;
        };
        let Some(date) = parse_list_date(&format!("{year}-{month}-{day}")) else {
            continue;
        };
        let Some(anchor) = row.select(&link_selector).next() else {
            continue;
        };
        let Some(link) = anchor.value().attr("href") else {
            continue;
        };
        let mut news = item(source, date, clean_text(anchor), resolve(base, link));
        if let Some(department) = row.select(&department_selector).next().map(clean_text) {
            let department = department
                .trim_start_matches("版權來自：")
                .trim_start_matches("版權來自:")
                .trim();
            if !department.is_empty() && department != source {
                news.department = if department.starts_with(source) {
                    department.to_owned()
                } else {
                    format!("{source}／{department}")
                };
            }
        }
        items.push(news);
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ocac_date_prefix_without_leaking_it_into_title() {
        let items = parse_ocac(
            "僑委會",
            r#"<ul class="text_list"><li><a href="/1">2026/08/06 僑務新聞</a></li></ul>"#,
            "https://example.test/list",
        )
        .unwrap();
        assert_eq!(items[0].date, "2026-08-06");
        assert_eq!(items[0].title, "僑務新聞");
    }

    #[test]
    fn parses_nps_json_rows() {
        let items = parse_cms_json(
            "國家公園署",
            r#"[{"publish_up":"2026-08-06T01:00:00Z","title":"公園新聞","id":"abc","content":"<p>完整公園新聞內文</p>","jsh_unit":{"name":"國家公園署"}}]"#,
        )
        .unwrap();
        assert_eq!(items[0].date, "2026-08-06");
        assert!(items[0].link.ends_with("/abc"));
        assert_eq!(items[0].full_text, "完整公園新聞內文");
    }

    #[test]
    fn parses_thb_open_data_rows() {
        let items = parse_thb_json(
            "公路局",
            r#"[{"Source":"https://www.thb.gov.tw/News_Content_table.aspx?n=12181&s=1","Title":"道路新聞","公告日期":"2026-08-03T16:37:00","內容":"<p>施工交管</p>","資料來源":"東區養護工程分局-秘書室"}]"#,
        )
        .unwrap();
        assert_eq!(items[0].date, "2026-08-03");
        assert_eq!(items[0].department, "公路局／東區養護工程分局-秘書室");
        assert_eq!(items[0].summary, "施工交管");
    }
}

/// The agency's public data preview is independent of the news site's browser
/// verification. Its three-day publication cadence is a reduced-coverage route.
pub fn parse_moenv_open_data(source: &str, body: &str) -> Result<Vec<NewsItem>, ScraperError> {
    let data: Value = serde_json::from_str(body)
        .map_err(|error| ScraperError::ParserRegression(error.to_string()))?;
    if data["success"] != true || data["code"] != 200 {
        return Err(ScraperError::SourceOutage(
            "official news datastore did not return a successful response".into(),
        ));
    }
    let rows = data["payload"]["records"].as_array().ok_or_else(|| {
        ScraperError::ParserRegression("official news datastore is missing records".into())
    })?;
    if rows.is_empty() {
        return Err(ScraperError::SourceOutage(
            "official news datastore returned no coverage".into(),
        ));
    }
    let mut items = Vec::new();
    for row in rows {
        match row["deletemark"].as_str() {
            Some("1") => continue,
            Some("0") => {}
            _ => {
                return Err(ScraperError::ParserRegression(
                    "missing official news deletion status".into(),
                ))
            }
        }
        let date = row["newsdate"]
            .as_str()
            .and_then(parse_list_date)
            .ok_or_else(|| {
                ScraperError::ParserRegression("missing official news publication date".into())
            })?;
        let title = row["newstitle"].as_str().unwrap_or_default().trim();
        let number = row["newsno"].as_str().unwrap_or_default().trim();
        let content = row["newscontent"].as_str().unwrap_or_default();
        if title.is_empty() || number.is_empty() || content.trim().is_empty() {
            return Err(ScraperError::ParserRegression(
                "incomplete official news record".into(),
            ));
        }
        // The dataset often uses "-" for RelativeUrl. Do not invent an article
        // address from NewsNo: it is not the news site's article identifier.
        let link = row["relativeurl"]
            .as_str()
            .and_then(|link| Url::parse(link).ok())
            .filter(|link| {
                matches!(link.scheme(), "http" | "https")
                    && link.username().is_empty()
                    && link.password().is_none()
                    && link.host_str().is_some_and(|host| {
                        host == "moenv.gov.tw" || host.ends_with(".moenv.gov.tw")
                    })
            })
            .map(|link| link.to_string())
            .unwrap_or_else(|| "https://data.moenv.gov.tw/dataset/detail/MNEWS_P_01".into());
        let mut news = item(source, date, title.to_owned(), link);
        news.department = row["newssource"]
            .as_str()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or(source)
            .to_owned();
        news.full_text = clean_text(Html::parse_fragment(content).root_element());
        news.summary = news.full_text.clone();
        items.push(news);
    }
    Ok(items)
}

#[cfg(test)]
mod moenv_datastore_tests {
    use super::*;
    #[test]
    fn public_datastore_preserves_dates_body_and_official_provenance() {
        let record = serde_json::json!({"newsno":"20261020135000", "newstitle":"環保綠點再升級",
            "newsdate":"2026-10-20 15:00:00", "newssource":"環境部綜合規劃司",
            "newscontent":"<p>官方新聞內文。</p>", "relativeurl":"-", "deletemark":"0"});
        let mut deleted = record.clone();
        deleted["deletemark"] = serde_json::json!("1");
        let response = serde_json::json!({"success":true,"code":200,"payload":{"records":[record.clone(),deleted]}});
        let items = parse_moenv_open_data("環境部", &response.to_string()).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].date, "2026-10-20");
        assert_eq!(items[0].department, "環境部綜合規劃司");
        assert_eq!(items[0].full_text, "官方新聞內文。");
        assert_eq!(
            items[0].link,
            "https://data.moenv.gov.tw/dataset/detail/MNEWS_P_01"
        );
        for body in [
            serde_json::json!({"success":false,"code":400}),
            serde_json::json!({"success":true,"code":200,"payload":{"records":[]}}),
        ] {
            assert!(parse_moenv_open_data("環境部", &body.to_string()).is_err());
        }
        let mut invalid = record;
        invalid["newsdate"] = serde_json::json!("not a publication date");
        assert!(parse_moenv_open_data(
            "環境部",
            &serde_json::json!({"success":true,"code":200,"payload":{"records":[invalid]}})
                .to_string()
        )
        .is_err());
    }
}

/// TPS publishes many news releases as PDF links with the publication date in
/// the visible title. Navigation links are not article rows or date evidence.
pub fn parse_tps_news(source: &str, body: &str, base: &str) -> Result<Vec<NewsItem>, ScraperError> {
    let document = Html::parse_document(body);
    let rows = require_rows(source, &document, "section.lp .list > ul > li")?;
    let link_selector = selector("a[href]");
    let numbering = Regex::new(r"^\d+\s+").expect("valid TPS row number regex");
    let publication_date =
        Regex::new(r"\d{2,4}年\s*\d{1,2}月\s*\d{1,2}日").expect("valid TPS publication date regex");
    let mut items = Vec::new();
    for row in rows {
        let anchor = row.select(&link_selector).next().ok_or_else(|| {
            ScraperError::ParserRegression("TPS news row is missing its publication link".into())
        })?;
        let title = numbering.replace(&clean_text(anchor), "").trim().to_owned();
        // The official list also contains undated association records. Do not
        // infer publication dates from PDF filenames or dates of past events.
        let Some(date) = publication_date
            .find(&title)
            .and_then(|matched| parse_list_date(matched.as_str()))
        else {
            continue;
        };
        let link = resolve(base, anchor.value().attr("href").unwrap());
        let url =
            Url::parse(&link).map_err(|error| ScraperError::ParserRegression(error.to_string()))?;
        if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
            return Err(ScraperError::ParserRegression(
                "TPS news row has an invalid publication link".into(),
            ));
        }
        items.push(item(source, date, title, link));
    }
    if items.is_empty() {
        return Err(ScraperError::ParserRegression(
            "TPS news list has no dated publications".into(),
        ));
    }
    Ok(items)
}

#[cfg(test)]
mod tps_tests {
    use super::*;
    #[test]
    fn official_list_uses_publication_titles_and_keeps_pdf_links() {
        let body = include_str!("../../tests/fixtures/tps-news-list.html");
        let items = parse_tps_news(
            "最高檢察署",
            body,
            "https://www.tps.moj.gov.tw/16314/1140948/",
        )
        .unwrap();
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].date, "2026-09-12");
        assert!(items[0].title.starts_with("115年9月12日新聞稿"));
        assert!(!items[0].title.starts_with("1 "));
        assert!(items[0].link.ends_with(".pdf?mediaDL=true"));
        assert_eq!(items[1].date, "2026-09-01");
        assert_eq!(items[2].date, "2026-08-19");
        assert!(items.iter().all(|item| item.date_source == "published"));
        for body in ["<nav><a href='/news'>115年9月12日新聞稿</a></nav>",
            "<section class='lp'><div class='list'><ul><li><a href='/news'>沒有發布日期</a></li></ul></div></section>"] {
            assert!(parse_tps_news("最高檢察署", body, "https://www.tps.moj.gov.tw/").is_err());
        }
    }
}

// The public CAS newslist page loads this full list before rendering its cards.
pub fn parse_cas_news(source: &str, body: &str) -> Result<Vec<NewsItem>, ScraperError> {
    #[derive(serde::Deserialize)]
    struct Row {
        #[serde(rename = "ID")]
        id: u64,
        #[serde(rename = "StartDate")]
        published: String,
        #[serde(rename = "Title")]
        title: String,
        #[serde(rename = "Content")]
        content: Option<String>,
    }
    let rows: Vec<Row> = serde_json::from_str(body)
        .map_err(|error| ScraperError::ParserRegression(error.to_string()))?;
    if rows.is_empty() {
        return Err(ScraperError::ParserRegression("empty CAS news list".into()));
    }
    rows.into_iter()
        .map(|row| {
            let date = parse_list_date(&row.published)
                .ok_or_else(|| ScraperError::ParserRegression("invalid CAS date".into()))?;
            if row.id == 0 || row.title.trim().is_empty() {
                return Err(ScraperError::ParserRegression("invalid CAS article".into()));
            }
            let mut article = item(
                source,
                date,
                row.title.trim().to_owned(),
                format!("https://www.cas.org.tw/#/newscontent?id={}", row.id),
            );
            if let Some(content) = row.content {
                article.full_text = clean_text(Html::parse_fragment(&content).root_element());
            }
            Ok(article)
        })
        .collect()
}
