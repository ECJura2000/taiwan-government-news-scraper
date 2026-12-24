use super::catalog::SourceRoute;
use super::html::{self, DatedListSelectors};
use super::{rss, special, NewsItem, ScraperError};
use scraper::{Html, Selector};

pub(crate) fn is_access_blocked_document(body: &str) -> bool {
    if rss::is_feed_document(body) {
        return false;
    }
    let lower = body.to_ascii_lowercase();
    // Cloudflare's terminal denial page is not the transient managed challenge.
    // Require the document title and its dedicated denial heading together so
    // an article discussing Cloudflare is not mistaken for an access failure.
    if lower.contains("cf-error-details") {
        let document = Html::parse_document(body);
        let title = Selector::parse("title").expect("valid title selector");
        let heading = Selector::parse("#cf-error-details h1").expect("valid heading selector");
        if document.select(&title).any(|node| {
            html::clean_text(node)
                .trim()
                .eq_ignore_ascii_case("Attention Required! | Cloudflare")
        }) && document.select(&heading).any(|node| {
            html::clean_text(node)
                .trim()
                .eq_ignore_ascii_case("Sorry, you have been blocked")
        }) {
            return true;
        }
    }
    lower.contains("incapsula incident id")
        || (lower.contains("request unsuccessful") && lower.contains("_incapsula_resource"))
        || (lower.contains("the url you requested has been blocked")
            && lower.contains("web page blocked!")
            && {
                let document = Html::parse_document(body);
                let title = Selector::parse("title").expect("valid title selector");
                let heading = Selector::parse("h3").expect("valid heading selector");
                document.select(&title).any(|node| {
                    html::clean_text(node)
                        .trim()
                        .eq_ignore_ascii_case("The URL you requested has been blocked")
                }) && document.select(&heading).any(|node| {
                    html::clean_text(node)
                        .trim()
                        .eq_ignore_ascii_case("Web Page Blocked!")
                })
            })
}

pub(crate) fn is_access_challenge_document(body: &str) -> bool {
    if rss::is_feed_document(body) {
        return false;
    }
    let lower = body.to_ascii_lowercase();
    if lower.contains("_cf_chl_opt") && lower.contains("/cdn-cgi/challenge-platform/") {
        let document = Html::parse_document(body);
        let title = Selector::parse("title").expect("valid title selector");
        return document.select(&title).any(|node| {
            let text = html::clean_text(node);
            ["Just a moment...", "請稍候...", "请稍候..."]
                .iter()
                .any(|title| text.trim().eq_ignore_ascii_case(title))
        });
    }
    if lower.contains("_incapsula_resource") {
        let document = Html::parse_document(body);
        let selector = Selector::parse("body").expect("valid body selector");
        return document
            .select(&selector)
            .next()
            .is_some_and(|body| !body.text().any(|text| !text.trim().is_empty()));
    }
    false
}

fn html_profile(source: &str) -> Option<DatedListSelectors<'static>> {
    let profile = match source {
        "行政院" => DatedListSelectors {
            item: "ul.grid.effect.list-group-item > li",
            link: "a[href]",
            title: ".title",
            date: ".date",
            summary: None,
            department: None,
            category: None,
        },
        "國防部" => DatedListSelectors {
            item: "div.news_list_box a.news_list",
            link: "a[href]",
            title: "div.title.headline-4, div.title.headline-h4",
            date: "div.date",
            summary: Some("p.content"),
            department: None,
            category: Some("div.category.body-2"),
        },
        "文策院" => DatedListSelectors {
            item: "div.right-card-area > ul > li",
            link: "a.maintitle[href]",
            title: "a.maintitle",
            date: "div.topbox div.date",
            summary: None,
            department: None,
            category: Some("div.classtag p"),
        },
        "中科院" => DatedListSelectors {
            item: "div.newsNavArea ul",
            link: "li.newsTit03 a[href]",
            title: "li.newsTit03 a[href]",
            date: "li.newsTit02",
            summary: None,
            department: None,
            category: None,
        },
        "國防院" => DatedListSelectors {
            item: "div.col-lg-6.card",
            link: "a[href]",
            title: "div.card-title",
            date: "p.time1",
            summary: None,
            department: None,
            category: None,
        },
        "運動部" => DatedListSelectors {
            item: "table tbody tr",
            link: "td[data-title='主題'] a[href]",
            title: "td[data-title='主題'] a[href]",
            date: "td[data-title='發布日期'] div.in, td[data-title='上版日期'] div.in",
            summary: None,
            department: Some("td[data-title='資料來源'] div.in"),
            category: None,
        },
        "中央銀行" => DatedListSelectors {
            item: "section.lp div.list ul li",
            link: "a[href]",
            title: "a[href]",
            date: "time",
            summary: None,
            department: None,
            category: None,
        },
        "內政部" => DatedListSelectors {
            item: "table tbody tr",
            link: "td:nth-child(3) a[href]",
            title: "td:nth-child(3) a[href]",
            date: "td:nth-child(1)",
            summary: None,
            department: Some("td:nth-child(2)"),
            category: None,
        },
        "消防署" => DatedListSelectors {
            item: "table tbody tr",
            link: "td:nth-child(1) a[href]",
            title: "td:nth-child(1) a[href]",
            date: "td:nth-child(3)",
            summary: None,
            department: Some("td:nth-child(2)"),
            category: None,
        },
        "國土管理署" => DatedListSelectors {
            item: "a[role='row'][href*='/ch/titlelist/news/']",
            link: "a[href]",
            title: "div[data-th='標題'] span",
            date: "div[data-th='發布日期'] span",
            summary: None,
            department: Some("div[data-th='單位分類'] span"),
            category: None,
        },
        "公路局" => DatedListSelectors {
            item: "#table_0 tbody tr",
            link: "td[data-title='標題'] a[href]",
            title: "td[data-title='標題'] a[href]",
            date: "td[data-title='公告日期']",
            summary: None,
            department: Some("td[data-title='公告單位']"),
            category: None,
        },
        "司法院" => DatedListSelectors {
            item: "table.table_list tbody tr, div.table_list table tbody tr",
            link: "td[data-title='標題'] a[href]",
            title: "td[data-title='標題'] a[href]",
            date: "td[data-title='張貼日']",
            summary: None,
            department: Some("td[data-title='單位/機關']"),
            category: None,
        },
        "教育部" => DatedListSelectors {
            item: "tr.question_tr",
            link: "td:nth-child(2) a[href]",
            title: "td:nth-child(2) a[href]",
            date: "td:nth-child(1)",
            summary: None,
            department: Some("td:nth-child(3)"),
            category: None,
        },
        "國教院" => DatedListSelectors {
            item: "ul.page-list > li",
            link: "a.txt[href], a[href]",
            title: "a.txt[href], a[href]",
            date: "div.page-list-info span.date, span.date",
            summary: None,
            department: Some("div.page-list-info span.unit, span.unit"),
            category: Some("div.page-list-info span.type, span.type"),
        },
        "衛生福利部" => DatedListSelectors {
            item: "section.list ul li",
            link: "a[href]",
            title: "p",
            date: "time",
            summary: None,
            department: None,
            category: None,
        },
        "國科會" => DatedListSelectors {
            item: "div.news_list.marb_30 a[href]",
            link: "a[href]",
            title: "h3",
            date: "div.date",
            summary: None,
            department: None,
            category: None,
        },
        "國家實驗研究院" => DatedListSelectors {
            item: "table.rwdTable tr",
            link: "td.title a[href]",
            title: "td.title a[href]",
            date: "td.date",
            summary: None,
            department: None,
            category: None,
        },
        "客委會" => DatedListSelectors {
            item: "div.list ul li",
            link: "a[href]",
            title: "p.subject",
            date: "p.color02",
            summary: None,
            department: None,
            category: None,
        },
        "觀光署" => DatedListSelectors {
            item: "div.columnBlock",
            link: "a.columnBlock-title[href]",
            title: "a.columnBlock-title[href]",
            date: "span.date",
            summary: None,
            department: None,
            category: None,
        },
        "農業金融署" => DatedListSelectors {
            item: "tbody tr",
            link: "td[data-th='標題'] a[href]",
            title: "td[data-th='標題'] a[href]",
            date: "td[data-th='發布日期']",
            summary: None,
            department: None,
            category: None,
        },
        "漁業署" => DatedListSelectors {
            item: "tbody tr",
            link: "td:first-child a[href]",
            title: "td:first-child a[href]",
            date: "td:last-child",
            summary: None,
            department: None,
            category: None,
        },
        "數位發展部" | "數位產業署" | "資通安全署" => DatedListSelectors {
            item: "ul#ListTable > li",
            link: "a[href]",
            title: ".title5",
            date: ".listDate",
            summary: None,
            department: Some(".listUnit"),
            category: None,
        },
        "環境部" => DatedListSelectors {
            item: ".JQ_List ul.list1 > li.listI, ul.list_group li, article.idx-news-card",
            link: "a[href]",
            title: ".idx-news-card__title, div.title, .title, h2, h3, a[href]:not(.clickBox)",
            date: ".idx-news-card__date, span.date, time, .date",
            summary: None,
            department: None,
            category: None,
        },
        "退輔會" => DatedListSelectors {
            item: "section.listTb table tbody tr",
            link: "td[data-title='標題'] a[href]",
            title: "td[data-title='標題'] a[href]",
            date: "td[data-title='發布日期']",
            summary: None,
            department: None,
            category: None,
        },
        "榮總" => DatedListSelectors {
            item: "table.stackedTable tbody tr, table tbody tr",
            link: "td:nth-child(3) a[href]",
            title: "td:nth-child(3) a[href]",
            date: "td:nth-child(1)",
            summary: None,
            department: Some("td:nth-child(2)"),
            category: None,
        },
        "故宮" => DatedListSelectors {
            item: "ul.mt-12.news-list > li",
            link: "a[href]",
            title: "a[href]",
            date: "span.mr-5",
            summary: None,
            department: None,
            category: None,
        },
        _ => return None,
    };
    Some(profile)
}

pub fn parse_route(
    source: &str,
    route: &SourceRoute,
    body: &str,
) -> Result<Vec<NewsItem>, ScraperError> {
    let records = parse_route_records(source, route, body)?;
    let mut items: Vec<_> = records.into_iter().map(|record| record.item).collect();
    if let Some(selectors) = &route.selectors {
        items.retain(|item| {
            !selectors
                .exclude_title_prefixes
                .iter()
                .any(|prefix| item.title.starts_with(prefix))
        });
    }
    Ok(items)
}

pub fn parse_route_records(
    source: &str,
    route: &SourceRoute,
    body: &str,
) -> Result<Vec<rss::FeedRecord>, ScraperError> {
    let items = parse_route_raw(source, route, body)?;
    let metadata =
        if route.kind == "rss" || route.parser.contains("rss") || rss::is_feed_document(body) {
            Some(rss::parse_feed_records(source, body)?)
        } else {
            None
        };
    let base = url::Url::parse(&route.url).ok();
    let mut html_publishers = std::collections::HashMap::new();
    let mut html_categories = std::collections::HashMap::new();
    if metadata.is_none() {
        if let Some(selectors) = &route.selectors {
            if selectors.department.is_some() || selectors.category.is_some() {
                let document = scraper::Html::parse_document(body);
                let html_base = document
                    .select(&scraper::Selector::parse("base[href]").expect("valid base selector"))
                    .next()
                    .and_then(|element| element.value().attr("href"))
                    .and_then(|href| base.as_ref().and_then(|base| base.join(href).ok()))
                    .filter(|candidate| {
                        base.as_ref()
                            .is_some_and(|base| candidate.origin() == base.origin())
                    })
                    .or_else(|| base.clone());
                let row_selector =
                    scraper::Selector::parse(&selectors.item).expect("validated row selector");
                let link_selector =
                    scraper::Selector::parse(&selectors.link).expect("validated link selector");
                let department_selector = selectors.department.as_ref().map(|department| {
                    scraper::Selector::parse(department).expect("validated department selector")
                });
                let category_selector = selectors.category.as_ref().map(|category| {
                    scraper::Selector::parse(category).expect("validated category selector")
                });
                let title_selector =
                    scraper::Selector::parse(&selectors.title).expect("validated title selector");
                let leading_date = selectors.strip_leading_date.then(|| {
                    regex::Regex::new(r"^\d{2,4}[-/.年]\d{1,2}[-/.月]\d{1,2}(?:日)?\s*")
                        .expect("valid leading date regex")
                });
                for row in document.select(&row_selector) {
                    let element = if row.value().attr("href").is_some() {
                        Some(row)
                    } else {
                        row.select(&link_selector).next()
                    };
                    let link = element
                        .and_then(|e| e.value().attr("href"))
                        .and_then(|href| html_base.as_ref().and_then(|b| b.join(href).ok()));
                    let label = department_selector
                        .as_ref()
                        .and_then(|selector| row.select(selector).next())
                        .map(html::clean_text)
                        .filter(|label| !label.is_empty());
                    if let Some(link) = link {
                        if let Some(label) = label {
                            html_publishers.insert(link.to_string(), label);
                        }
                        if let Some(selector) = &category_selector {
                            let mut first_category = row
                                .select(selector)
                                .next()
                                .map(html::clean_text)
                                .unwrap_or_default();
                            if first_category.is_empty() {
                                if let Some(label) = &selectors.category_label {
                                    first_category = label.clone();
                                }
                            }
                            let categories: Vec<_> = row
                                .select(selector)
                                .map(html::clean_text)
                                .filter(|category| !category.is_empty())
                                .collect();
                            let title = row.select(&title_selector).next().map(|element| {
                                let title = selectors
                                    .title_attribute
                                    .as_deref()
                                    .and_then(|attribute| element.value().attr(attribute))
                                    .map(|value| {
                                        value.split_whitespace().collect::<Vec<_>>().join(" ")
                                    })
                                    .filter(|value| !value.is_empty())
                                    .unwrap_or_else(|| html::clean_text(element));
                                leading_date.as_ref().map_or_else(
                                    || title.clone(),
                                    |pattern| pattern.replace(&title, "").trim().to_owned(),
                                )
                            });
                            if let Some(title) = title.filter(|_| !categories.is_empty()) {
                                html_categories
                                    .insert((link.to_string(), title, first_category), categories);
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(items
        .into_iter()
        .enumerate()
        .map(|(index, mut item)| {
            if url::Url::parse(&item.link).is_err() {
                if let Some(link) = base.as_ref().and_then(|base| base.join(&item.link).ok()) {
                    item.link = link.to_string();
                }
            }
            let publisher = if let Some(records) = &metadata {
                records
                    .get(index)
                    .and_then(|record| record.publisher.clone())
            } else {
                html_publishers.get(&item.link).cloned().or_else(|| {
                    (item.department != source).then(|| {
                        item.department
                            .strip_prefix(&format!("{source}／"))
                            .unwrap_or(&item.department)
                            .to_owned()
                    })
                })
            };
            let categories = metadata
                .as_ref()
                .and_then(|records| records.get(index))
                .map(|record| record.categories.clone())
                .or_else(|| {
                    html_categories
                        .get(&(item.link.clone(), item.title.clone(), item.category.clone()))
                        .cloned()
                })
                .unwrap_or_else(|| {
                    if item.category.is_empty() {
                        Vec::new()
                    } else {
                        vec![item.category.clone()]
                    }
                });
            rss::FeedRecord {
                item,
                publisher,
                categories,
            }
        })
        .collect())
}

fn parse_route_raw(
    source: &str,
    route: &SourceRoute,
    body: &str,
) -> Result<Vec<NewsItem>, ScraperError> {
    if is_access_blocked_document(body) {
        return Err(ScraperError::AccessBlocked(
            "official endpoint returned an Incapsula access-denied document".into(),
        ));
    }
    if is_access_challenge_document(body) {
        return Err(ScraperError::AccessBlocked(
            "official endpoint returned a verification interstitial".into(),
        ));
    }
    if route.kind == "rss" || route.parser.contains("rss") || rss::is_feed_document(body) {
        let mut items = rss::parse_feed(source, body)?;
        if source == "金管會" && route.kind == "rss" {
            static BULLETIN_CONTACT: std::sync::LazyLock<regex::Regex> =
                std::sync::LazyLock::new(|| {
                    regex::Regex::new(
                        r"聯絡單位：證券期貨局[^。]{1,60}聯絡電話[:：]\s*\(02\)\d{4}-\d{4}$",
                    )
                    .expect("valid FSC bulletin contact")
                });
            for item in &mut items {
                // FSC publishes complete releases in description. Leave short
                // previews and unfamiliar endings for normal detail fetching.
                let text = &item.summary;
                let release = text.contains("聯絡單位")
                    && text.contains("聯絡電話")
                    && text.ends_with("本會民意信箱");
                let bulletin = item.title.contains("證券期貨局每日新聞")
                    && text.starts_with("壹、公開發行公司等動態")
                    && text.contains("貳、證券投資信託基金案件")
                    && (text.ends_with("解除申報生效案：無。") || BULLETIN_CONTACT.is_match(text));
                if (release || bulletin) && !text.contains("......") && !text.contains('…') {
                    item.full_text.clone_from(text);
                }
            }
        }
        if source == "農業部" {
            for item in &mut items {
                item.full_text = item.summary.clone();
            }
        }
        if source == "經濟部" && route.parser == "moea-rss-full-text" {
            for item in &mut items {
                item.full_text = item.summary.clone();
                if let Some(department) = item.department.strip_prefix(source) {
                    let department = department.trim_start_matches(['／', '/', ' ']).trim();
                    if !department.is_empty() {
                        item.department = format!("{source}／{department}");
                    }
                }
            }
        }
        return Ok(items);
    }

    if route.parser == "tps-html" {
        return special::parse_tps_news(source, body, &route.url);
    }

    if route.parser == "cas-news-json" {
        return special::parse_cas_news(source, body);
    }

    if route.parser == "moenv-open-data-json" {
        return special::parse_moenv_open_data(source, body);
    }

    match source {
        "國家公園署" | "國土管理署" => return special::parse_cms_json(source, body),
        "公路局" if route.parser == "thb-json" => return special::parse_thb_json(source, body),
        "公路局" if route.parser == "thb-xml" => return special::parse_thb_xml(source, body),
        "外交部" => return special::parse_mofa(source, body, &route.url),
        "僑委會" => return special::parse_ocac(source, body, &route.url),
        "防檢署" => return special::parse_aphia(source, body, &route.url),
        "交通部" => return special::parse_motc(source, body, &route.url),
        "勞動部" => return special::parse_labor_list(source, body, &route.url, "h3 a[href]"),
        "勞動基金運用局" => {
            return special::parse_labor_list(source, body, &route.url, "div.item_title a[href]")
        }
        "中選會" => return special::parse_cec(source, body, &route.url),
        "疾管署" => return special::parse_cdc(source, body, &route.url),
        "國家資通安全研究院" => return special::parse_nics(source, body, &route.url),
        "經濟部" if route.parser == "moea-html" => {
            return special::parse_moea(source, body, &route.url)
        }
        "二二八事件紀念基金會" => {
            return special::parse_228_announcements(source, body, &route.url)
        }
        _ => {}
    }

    if let Some(selectors) = &route.selectors {
        let profile = DatedListSelectors {
            item: &selectors.item,
            link: &selectors.link,
            title: &selectors.title,
            date: &selectors.date,
            summary: selectors.summary.as_deref(),
            department: selectors.department.as_deref(),
            category: selectors.category.as_deref(),
        };
        let mut items = html::parse_dated_list_with_title_attribute(
            source,
            body,
            &route.url,
            &profile,
            selectors.title_attribute.as_deref(),
        )?;
        if let Some(label) = &selectors.category_label {
            for item in &mut items {
                if item.category.is_empty() {
                    item.category = label.clone();
                }
            }
        }
        if selectors.strip_leading_date {
            let leading_date = regex::Regex::new(r"^\d{2,4}[-/.年]\d{1,2}[-/.月]\d{1,2}(?:日)?\s*")
                .expect("valid leading date regex");
            for item in &mut items {
                item.title = leading_date.replace(&item.title, "").trim().to_owned();
            }
        }
        return Ok(items);
    }

    if let Some(profile) = html_profile(source) {
        let mut items = html::parse_dated_list(source, body, &route.url, &profile)?;
        if matches!(source, "運動部" | "國防部" | "客委會" | "環境部") && items.is_empty()
        {
            return Err(ScraperError::ParserRegression(format!(
                "{source} 頁面存在列表但無法解析任何新聞日期與標題"
            )));
        }
        if source == "環境部" {
            let trailing_date = regex::Regex::new(r"\s+\d{2,4}-\d{1,2}-\d{1,2}$")
                .expect("valid trailing date regex");
            for item in &mut items {
                item.title = trailing_date.replace(&item.title, "").trim().to_owned();
            }
        }
        if source == "榮總" {
            let leading_label = regex::Regex::new(r"^點擊前往\s*")
                .expect("valid Veterans General Hospital title regex");
            for item in &mut items {
                item.title = leading_label.replace(&item.title, "").trim().to_owned();
            }
        }
        return Ok(items);
    }

    match route.parser.as_str() {
        "ey-html" => unreachable!("Executive Yuan profile dispatched above"),
        "primary"
        | "standard"
        | "mjac-html"
        | "afna-html"
        | "fa-html"
        | "sfaa-html"
        | "mohw-source-filter"
        | "moenv-html"
        | "moenv-news-portal-browser"
        | "pcc-html" => html::parse_link_list(source, body, Some(&route.url), "a[href]"),
        parser => Err(ScraperError::ParserRegression(format!(
            "unsupported Rust parser adapter: {parser}"
        ))),
    }
}

pub fn parse_detail_full_text(source: &str, body: &str) -> String {
    if is_access_blocked_document(body) || is_access_challenge_document(body) {
        return String::new();
    }
    let source_selectors: &[&str] = match source {
        "財團法人台灣優良農產品發展協會" => &["#postblock .post-block"],
        "國防部" => &["div.maincontent"],
        "消防署" => &["article.pageContent"],
        "漁業署" => &[".article-info dl.full > dd"],
        "農業部種苗改良繁殖場" => &[".detail_box .detail_txt"],
        "行政院" => &[".words_content .data_left"],
        "高速公路局" => &[".FCKdetail"],
        "交通部" => &[".d_subnews .editor"],
        "外交部" | "文化部" => &["#CCMS_Content .essay .p"],
        "陸委會" => &[".area-essay.page-caption-p .essay .p"],
        "教育部" => &["#ContentPlaceHolder1_divcontent"],
        "勞動部" => &["section.cp"],
        "金管會" => &[".maincontent .page-edit"],
        "海巡署" | "偵防分署" => &[".commoncpxsl > div:not([class])"],
        "客委會" => &["div.d_sub div.sub_list div.editor"],
        "數位發展部" | "數位產業署" | "資通安全署" => {
            &[".article1.cpArticle", ".cpArticle", "article"]
        }
        "國科會" => &[".articleContent", ".article-content", "article"],
        "經濟部" => &[
            "#divPageDetail_Content .div-left-info",
            "#ctl00_ContentPlaceHolder1_divContent",
            ".article-content",
            ".cpArticle",
            "article",
        ],
        _ => &[],
    };
    const GENERIC_SELECTORS: &[&str] = &[
        "[itemprop='articleBody']",
        ".article-body",
        ".articleBody",
        ".article-content",
        ".article_content",
        ".news-content",
        ".news_content",
        ".detail-content",
        ".detail_content",
        ".cpArticle",
        ".cp-content",
        ".cp_content",
        "main article",
        "article",
    ];
    let document = Html::parse_document(body);
    for (raw_selector, source_specific) in source_selectors
        .iter()
        .map(|selector| (*selector, true))
        .chain(GENERIC_SELECTORS.iter().map(|selector| (*selector, false)))
    {
        let Ok(selector) = Selector::parse(raw_selector) else {
            continue;
        };
        let Some(container) = document.select(&selector).next() else {
            continue;
        };
        let text = clean_article_text(container);
        if !text.is_empty() && (source_specific || text.chars().count() >= 80) {
            return text;
        }
    }
    String::new()
}

/// A title/date page with official PDF attachments is not an HTML article.
pub fn detail_empty_reason(source: &str, body: &str) -> &'static str {
    if source == "金管會" {
        let document = Html::parse_document(body);
        let title = Selector::parse(".maincontent .subject h3").unwrap();
        let content = Selector::parse(".maincontent .page-edit").unwrap();
        let attachments = Selector::parse(".acces a[href]").unwrap();
        if document
            .select(&title)
            .any(|element| !html::clean_text(element).is_empty())
            && document.select(&content).next().is_none()
            && document.select(&attachments).any(|element| {
                element
                    .value()
                    .attr("href")
                    .is_some_and(|link| link.to_ascii_lowercase().contains(".pdf"))
            })
        {
            return "attachment_only";
        }
    }
    "empty_detail_text"
}

// Article containers may include controls or executable code. These are never news.
fn clean_article_text(container: scraper::ElementRef<'_>) -> String {
    container
        .descendants()
        .filter_map(|node| {
            let text = node.value().as_text()?;
            let excluded = node
                .ancestors()
                .filter_map(scraper::ElementRef::wrap)
                .any(|ancestor| {
                    matches!(
                        ancestor.value().name(),
                        "script" | "style" | "nav" | "footer" | "aside" | "button" | "noscript"
                    ) || ancestor.value().attr("hidden").is_some()
                        || ancestor.value().attr("aria-hidden") == Some("true")
                        || ancestor.value().attr("id") == Some("AttFile")
                        || ancestor.value().classes().any(|class| {
                            matches!(
                                class,
                                "publish_info_top" | "publish_info_down" | "pic" | "subject"
                            )
                        })
                });
            (!excluded).then_some(text.as_ref())
        })
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    #[test]
    fn nfa_detail_uses_the_news_article_instead_of_an_earlier_layout_article() {
        let body = r#"<html><body><article>首頁導覽</article>
        <article class="pageContent"><h3>防災交流會</h3>
        <span>消防署舉辦全國防災交流會。</span><br>
        <span>中央與地方共同提升防救災韌性。</span>
        <script>tracking()</script></article><footer>網站頁尾</footer></body></html>"#;
        let text = super::parse_detail_full_text("消防署", body);
        assert!(text.contains("消防署舉辦全國防災交流會。"));
        assert!(text.contains("中央與地方共同提升防救災韌性。"));
        for excluded in ["首頁導覽", "tracking()", "網站頁尾"] {
            assert!(!text.contains(excluded));
        }
    }

    #[test]
    fn cloudflare_terminal_denial_is_access_blocked_not_parser_regression() {
        let denied = r#"<html><head><title>Attention Required! | Cloudflare</title></head><body><div id="cf-error-details"><h1>Sorry, you have been blocked</h1></div></body></html>"#;
        assert!(super::is_access_blocked_document(denied));
        assert!(!super::is_access_challenge_document(denied));
        let route: crate::scraper::catalog::SourceRoute = serde_json::from_value(serde_json::json!({
            "id":"browser", "url":"https://official.test/news", "kind":"browser", "parser":"moea-html"
        })).unwrap();
        assert!(matches!(
            super::parse_route_records("經濟部", &route, denied),
            Err(crate::scraper::ScraperError::AccessBlocked(_))
        ));
        assert!(super::parse_detail_full_text("經濟部", denied).is_empty());
        assert!(!super::is_access_blocked_document(
            &denied.replace("<h1>", "<p>").replace("</h1>", "</p>")
        ));
        let feed = format!("<rss><channel><item><title>防火牆說明</title><description><![CDATA[{denied}]]></description></item></channel></rss>");
        assert!(!super::is_access_blocked_document(&feed));
    }

    #[test]
    fn firewall_block_page_is_access_failure_for_browser_rss_and_not_empty_week() {
        let blocked = "<html><head><title>The URL you requested has been blocked</title></head><body><h3>Web Page Blocked!</h3></body></html>";
        assert!(super::is_access_blocked_document(blocked));
        let route: crate::scraper::catalog::SourceRoute = serde_json::from_value(serde_json::json!({
            "id":"browser-feed", "url":"https://official.test/feed", "kind":"browser", "parser":"standard-rss"
        })).unwrap();
        assert!(matches!(
            super::parse_route_records("主計總處", &route, blocked),
            Err(crate::scraper::ScraperError::AccessBlocked(_))
        ));
        let feed = format!("<rss><channel><item><title>防火牆說明</title><link>https://official.test/article</link><description><![CDATA[{blocked}]]></description></item></channel></rss>");
        assert!(!super::is_access_blocked_document(&feed));
        assert_eq!(
            super::parse_route_records("主計總處", &route, &feed)
                .unwrap()
                .len(),
            1
        );
        assert!(
            super::parse_route_records("主計總處", &route, "<html>Unavailable</html>").is_err()
        );
    }

    #[test]
    fn managed_challenge_is_not_a_feed_or_article_and_resources_alone_are_not_blocked() {
        let challenge = r#"<html><head><title>Just a moment...</title><script>window._cf_chl_opt = {};</script></head><body><script src="/cdn-cgi/challenge-platform/h/g/orchestrate/chl_page/v1"></script></body></html>"#;
        assert!(super::is_access_challenge_document(challenge));
        for title in ["請稍候...", "请稍候..."] {
            let localized = challenge.replace("Just a moment...", title);
            assert!(super::is_access_challenge_document(&localized));
            assert!(super::parse_detail_full_text("財團法人農業科技研究院", &localized).is_empty());
            assert!(!super::is_access_challenge_document(
                &localized.replace("_cf_chl_opt", "news_options")
            ));
        }
        let route: crate::scraper::catalog::SourceRoute = serde_json::from_value(serde_json::json!({"id":"rss","url":"https://example.test/rss","kind":"rss","parser":"standard-rss"})).unwrap();
        assert!(matches!(
            super::parse_route("文化部", &route, challenge),
            Err(crate::scraper::ScraperError::AccessBlocked(_))
        ));
        assert!(super::parse_detail_full_text("文化部", challenge).is_empty());
        let normal = r#"<html><head><title>新聞</title><script src="/cdn-cgi/challenge-platform/script.js"></script></head><body><p>官方新聞正文</p><script>window._cf_chl_opt = {};</script></body></html>"#;
        assert!(!super::is_access_challenge_document(normal));
        let blank = r#"<html><head><script src="/_Incapsula_Resource"></script></head><body></body></html>"#;
        assert!(super::is_access_challenge_document(blank));
        assert!(!super::is_access_challenge_document(
            &blank.replace("<body></body>", "<body><p>官方新聞</p></body>")
        ));
        let feed = format!("<rss><channel><item><title>驗證頁說明</title><description><![CDATA[{challenge}]]></description></item></channel></rss>");
        assert!(!super::is_access_challenge_document(&feed));
    }

    #[test]
    fn rss_dispatch_precedes_source_specific_html_and_json_parsers() {
        let route: crate::scraper::catalog::SourceRoute = serde_json::from_value(serde_json::json!({"id":"rss", "url":"https://example.test/rss", "kind":"rss", "parser":"standard-rss"})).unwrap();
        let body = "<rss><channel><item><title>新聞</title><link>https://example.test/1</link><pubDate>2026-10-05</pubDate></item></channel></rss>";
        for source in ["外交部", "交通部", "勞動部", "疾管署", "國家公園署"] {
            let items = super::parse_route(source, &route, body).unwrap();
            assert_eq!(items.len(), 1, "{source}");
            assert_eq!(items[0].source, source);
        }
        assert!(super::parse_route("外交部", &route, "<html>Unavailable</html>").is_err());
    }

    use super::*;

    #[test]
    fn pdf_only_article_keeps_missing_html_distinct_from_a_parser_failure() {
        let body = include_str!("../../tests/fixtures/fsc_attachment_only.html");
        assert!(parse_detail_full_text("金管會", body).is_empty());
        assert_eq!(detail_empty_reason("金管會", body), "attachment_only");
        assert_eq!(
            detail_empty_reason("金管會", "<div class='newslist'>列表</div>"),
            "empty_detail_text"
        );
        assert_eq!(detail_empty_reason("其他來源", body), "empty_detail_text");
    }

    #[test]
    fn verified_official_detail_containers_recover_text_without_page_chrome() {
        for (source, body) in [
            (
                "行政院",
                include_str!("../../tests/fixtures/ey_detail.html"),
            ),
            (
                "高速公路局",
                include_str!("../../tests/fixtures/freeway_detail.html"),
            ),
            (
                "交通部",
                include_str!("../../tests/fixtures/motc_detail.html"),
            ),
            (
                "外交部",
                include_str!("../../tests/fixtures/mofa_detail.html"),
            ),
            (
                "教育部",
                include_str!("../../tests/fixtures/edu_detail.html"),
            ),
            (
                "文化部",
                include_str!("../../tests/fixtures/moc_detail.html"),
            ),
            (
                "勞動部",
                include_str!("../../tests/fixtures/mol_detail.html"),
            ),
            (
                "金管會",
                include_str!("../../tests/fixtures/fsc_detail.html"),
            ),
            (
                "海巡署",
                include_str!("../../tests/fixtures/cga_detail.html"),
            ),
        ] {
            let text = parse_detail_full_text(source, body);
            assert!(text.chars().count() >= 80, "{source}: {text}");
            assert!(!text.contains("excluded_"), "{source}: {text}");
        }
        assert!(
            parse_detail_full_text("金管會", "<div class='newslist'>列表不是正文</div>").is_empty()
        );
        assert!(parse_detail_full_text("行政院", "<div class='words_content'><div class='data_left'><script>fake article</script></div></div>").is_empty());
    }

    #[test]
    fn fishery_detail_keeps_body_without_metadata_or_navigation() {
        let text = parse_detail_full_text(
            "漁業署",
            include_str!("../../tests/fixtures/fa_detail.html"),
        );
        assert!(text.contains("供水系統正常"));
        assert!(text.contains("提供船員更完善、友善的服務環境"));
        assert!(!text.contains("excluded_"));
        assert!(parse_detail_full_text(
            "漁業署",
            "<div class='article-info'><dl><dt>發佈日期</dt><dd>115年09月13日</dd></dl></div>"
        )
        .is_empty());
    }

    #[test]
    fn defense_and_hakka_detail_containers_exclude_page_navigation() {
        for (source, article) in [
            ("國防部", "<div class='maincontent'><p>第一段內文</p><p>最後一段內文</p></div>"),
            ("客委會", "<div class='d_sub'><div class='sub_list'><div class='editor'><p>第一段內文</p><p>最後一段內文</p></div></div></div>"),
        ] {
            let body = format!("<nav>導覽選單</nav>{article}<footer>頁尾資訊</footer>");
            let text = parse_detail_full_text(source, &body);
            assert_eq!(text, "第一段內文 最後一段內文");
        }
    }

    #[test]
    fn defense_current_and_legacy_lists_resolve_root_base_links() {
        let source = crate::scraper::catalog::find_source("國防部").unwrap();
        let route = crate::scraper::catalog::routes_for(source).remove(0);
        for (title_class, date) in [
            ("headline-h4", "115.10.02"),
            ("headline-4", "<span class='en'>2026.10.02</span>"),
        ] {
            let body = format!("<base href='/'><div class='news_list_box'><a class='news_list' href='news/pressrelease/123'><div class='date'>{date}</div><div class='title {title_class}'>測試新聞</div><p class='content'>列表摘要</p></a></div>");
            let items = parse_route("國防部", &route, &body).unwrap();
            assert_eq!(items.len(), 1);
            assert_eq!(items[0].date, "2026-10-02");
            assert_eq!(
                items[0].link,
                "https://www.mnd.gov.tw/news/pressrelease/123"
            );
            assert_eq!(items[0].summary, "列表摘要");
        }
        let body = "<div class='news_list_box'><a class='news_list' href='/1'><div class='title headline-h4'>新聞</div><div class='date'>格式已改</div></a></div>";
        assert!(matches!(
            parse_route("國防部", &route, body),
            Err(ScraperError::ParserRegression(_))
        ));
    }

    #[test]
    fn access_denied_is_not_a_parser_failure_or_resource_script_false_positive() {
        let source = crate::scraper::catalog::find_source("公路局").unwrap();
        for route in crate::scraper::catalog::routes_for(source) {
            assert!(matches!(
                parse_route(
                    "公路局",
                    &route,
                    "<html>Request unsuccessful<iframe src='/_Incapsula_Resource'></iframe></html>"
                ),
                Err(ScraperError::AccessBlocked(_))
            ));
        }
        assert!(is_access_blocked_document(
            "<html>Incapsula incident ID: 123</html>"
        ));
        assert!(!is_access_blocked_document(
            "<script src='/_Incapsula_Resource'></script><main>新聞</main>"
        ));
    }

    #[test]
    fn declared_foundation_selectors_parse_date_title_and_link() {
        let route = SourceRoute {
            id: "test".into(),
            url: "https://example.test/news".into(),
            kind: "html".into(),
            parser: "standard".into(),
            priority: 1,
            official: true,
            coverage_reduced: false,
            selectors: Some(crate::scraper::catalog::RouteSelectors {
                item: "article".into(),
                link: "a".into(),
                title: "h2".into(),
                date: "time".into(),
                summary: None,
                department: None,
                category: None,
                exclude_title_prefixes: Vec::new(),
                category_label: None,
                strip_leading_date: false,
                ..Default::default()
            }),
            transport: None,
            ..Default::default()
        };
        let body =
            r#"<article><a href="/n/1"><h2>公告標題</h2><time>2026/09/28</time></a></article>"#;
        let items = parse_route("測試法人", &route, body).expect("fixture parses");
        assert_eq!(items[0].title, "公告標題");
        assert_eq!(items[0].date, "2026-09-28");
        assert_eq!(items[0].link, "https://example.test/n/1");
    }

    #[test]
    fn official_foundation_card_samples_keep_original_links_and_categories() {
        let samples = [
            (
                "金門酒廠胡璉文化藝術基金會",
                r#"<li class="elementor-icon-list-item"><a href="/notice"><span class="elementor-icon-list-text">2026/08/28 【公告】胡璉獎助學金開放申請</span></a></li>"#,
                "【公告】胡璉獎助學金開放申請",
                "https://kkl-hulien.org.tw/notice",
                "機構公告",
            ),
            (
                "國家文化藝術基金會",
                r#"<div class="newsCard"><a href="/news_detail.html?sid=874"><span class="date">2026/09/16</span><span class="type">一般公告</span><div class="title">慎防冒名詐騙訊息</div></a></div>"#,
                "慎防冒名詐騙訊息",
                "https://www.ncafroc.org.tw/news_detail.html?sid=874",
                "一般公告",
            ),
            (
                "威權統治時期國家不法行為被害者權利回復基金會",
                r#"<div class="thumbnail"><span class="label-category">新聞稿</span><span class="date">2026/09/24 (四)</span><a class="doc-title" href="/presses/222">權利回復基金會9月通過賠償案</a></div>"#,
                "權利回復基金會9月通過賠償案",
                "https://www.rrf.org.tw/presses/222",
                "新聞稿",
            ),
            (
                "賑災基金會",
                r#"<article><a href="/posts/339"><time>2026/08/26</time><h1>豪雨賑助核給說明表</h1></a></article>"#,
                "豪雨賑助核給說明表",
                "https://www.tf4dr.org/posts/339",
                "機構公告",
            ),
        ];
        for (source, body, title, link, category) in samples {
            let route = crate::scraper::catalog::routes_for(
                crate::scraper::catalog::find_source(source).unwrap(),
            )
            .into_iter()
            .find(|route| route.kind == "html")
            .unwrap();
            let items = parse_route(source, &route, body).unwrap();
            assert_eq!(items.len(), 1, "{source}");
            assert_eq!(items[0].title, title);
            assert_eq!(items[0].link, link);
            assert_eq!(items[0].category, category);
            assert_eq!(items[0].department, source);
        }
    }

    #[test]
    fn museum_hiring_is_excluded_and_228_notice_is_classified() {
        let museum = crate::scraper::catalog::routes_for(
            crate::scraper::catalog::find_source("臺灣博物館文教基金會").unwrap(),
        )
        .remove(0);
        let museum_body = r#"<li class="item reveal-list"><a href="/job"><time>2026/09/24</time><h3>【徵才】本會招募會計人員</h3></a></li><li class="item reveal-list"><a href="/event"><time>2026/09/23</time><h3>博物館國際交流活動</h3></a></li>"#;
        let records = parse_route_records("臺灣博物館文教基金會", &museum, museum_body).unwrap();
        let (items, decisions) = crate::scraper::filter::apply(
            crate::scraper::catalog::find_source("臺灣博物館文教基金會").unwrap(),
            &museum,
            records,
        );
        assert_eq!(decisions.len(), 1);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].link, "https://www.taiwan-museum.org.tw/event");

        let memorial = crate::scraper::catalog::routes_for(
            crate::scraper::catalog::find_source("二二八事件紀念基金會").unwrap(),
        )
        .remove(0);
        let memorial_body = r#"<a data-testid="linkElement" aria-label="【公告】中秋節連假開館資訊/2026-09-21" href="/newsimage/2026-09-21"></a><a data-testid="linkElement" aria-label="首頁" href="/"></a>"#;
        let items = parse_route("二二八事件紀念基金會", &memorial, memorial_body).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "【公告】中秋節連假開館資訊");
        assert_eq!(items[0].category, "機構公告");
    }

    fn route(parser: &str) -> SourceRoute {
        SourceRoute {
            id: "test".into(),
            url: "https://example.test/list".into(),
            kind: "html".into(),
            parser: parser.into(),
            priority: 1,
            official: true,
            coverage_reduced: false,
            selectors: None,
            transport: None,
            ..Default::default()
        }
    }

    #[test]
    fn dispatches_tps_publication_dates_before_week_filtering() {
        let records = parse_route_records(
            "最高檢察署",
            &route("tps-html"),
            include_str!("../../tests/fixtures/tps-news-list.html"),
        )
        .unwrap();
        assert_eq!(records.len(), 3);
        assert_eq!(records[1].item.date, "2026-09-01");
        assert!(records.iter().all(|record| !record.item.date.is_empty()));
    }

    #[test]
    fn dispatches_executive_yuan_adapter() {
        let items = parse_route(
            "行政院",
            &route("ey-html"),
            include_str!("../../tests/fixtures/ey_list.html"),
        )
        .unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].date, "2026-08-06");
        assert_eq!(items[0].title, "政院推動主權 AI 建設");
        assert_eq!(items[0].summary, "");
        assert_eq!(
            items[0].link,
            "https://example.test/Page/9277F759E41CCD91/item-one"
        );
        assert_eq!(items[1].date, "2026-08-05");
    }

    #[test]
    fn agriculture_rss_description_is_reused_as_full_text() {
        let mut rss_route = route("standard");
        rss_route.kind = "rss".into();
        rss_route.url = "https://www.moa.gov.tw/open_data.php?format=rss&func=news_agri".into();
        let items = parse_route(
            "農業部",
            &rss_route,
            r#"<rss><channel><item><title>農業新聞</title><link>https://www.moa.gov.tw/news/1</link><description><![CDATA[<p>農業新聞完整內文</p>]]></description><pubDate>2026-09-20</pubDate></item></channel></rss>"#,
        )
        .unwrap();

        assert_eq!(items[0].summary, "農業新聞完整內文");
        assert_eq!(items[0].full_text, "農業新聞完整內文");
    }

    #[test]
    fn parses_current_sports_ministry_date_label() {
        let body = r#"
            <table><tbody><tr>
              <td data-title="主題"><div class="in"><a href="/News_Content/309/23641">總統盃街舞大賽預賽啟動</a></div></td>
              <td data-title="資料來源"><div class="in">運動部全民運動署</div></td>
              <td data-title="發布日期"><div class="in">2026-08-29</div></td>
            </tr></tbody></table>
        "#;
        let mut sports_route = route("sports-html");
        sports_route.url = "https://www.sports.gov.tw/News/309".into();
        let items = parse_route("運動部", &sports_route, body).unwrap();

        assert_eq!(items.len(), 1);
        assert_eq!(items[0].date, "2026-08-29");
        assert_eq!(items[0].title, "總統盃街舞大賽預賽啟動");
        assert_eq!(items[0].department, "運動部／運動部全民運動署");
        assert_eq!(
            items[0].link,
            "https://www.sports.gov.tw/News_Content/309/23641"
        );
    }

    #[test]
    fn rejects_unrendered_sports_ministry_template() {
        let body = r#"
            <table><tbody><tr v-for="item in items">
              <td data-title="主題"><a :href="item.Path">{{item.主題}}</a></td>
              <td data-title="發布日期"><div class="in">{{item.發布日期}}</div></td>
            </tr></tbody></table>
        "#;
        let mut sports_route = route("sports-html");
        sports_route.url = "https://www.sports.gov.tw/News/309".into();
        let error = parse_route("運動部", &sports_route, body).unwrap_err();

        assert!(matches!(error, ScraperError::ParserRegression(_)));
    }

    #[test]
    fn rejects_unregistered_adapter_names() {
        let error = parse_route("測試", &route("missing-adapter"), "<html></html>").unwrap_err();
        assert!(matches!(error, ScraperError::ParserRegression(_)));
    }

    #[test]
    fn extracts_complete_detail_text_without_the_legacy_excerpt_limit() {
        let body = format!(
            "<article class='cpArticle'><p>{}</p><p>第二段</p></article>",
            "字".repeat(1_250)
        );
        let full_text = parse_detail_full_text("數位發展部", &body);
        assert_eq!(full_text.chars().count(), 1_254);
        assert!(full_text.ends_with("第二段"));
    }

    #[test]
    fn tss_agriculture_detail_keeps_article_body_without_page_controls() {
        let body = include_str!("../../tests/fixtures/tss_agriculture_detail.html");
        let text = parse_detail_full_text("農業部種苗改良繁殖場", body);
        assert!(text.contains("種苗5號-夏之戀"));
        assert!(text.contains("縮短繁殖與栽培時間"));
        assert!(!text.contains("首頁"));
        assert!(!text.contains("友善列印"));
        assert!(!text.contains("附件下載"));
        assert!(!text.contains("版權所有"));
        assert!(parse_detail_full_text("未宣告來源", body).is_empty());
    }

    #[test]
    fn cas_spa_detail_keeps_official_body_without_navigation_or_footer() {
        let body =
            include_str!("../../tests/fixtures/four-ministry-agriculture/source-056-detail.html");
        let text = parse_detail_full_text("財團法人台灣優良農產品發展協會", body);
        assert!(text.contains("本會長期致力於食品安全衛生教育"));
        assert!(text.contains("marathon@chinee-haccp.on"));
        assert!(!text.contains("CAS驗證機構"));
        assert!(!text.contains("Copyright"));
        assert!(!text.contains("返回"));
    }

    #[test]
    fn moda_official_detail_fixture_keeps_article_body_not_page_chrome() {
        let body = include_str!("../../tests/fixtures/moda_detail_20640.html");
        let text = parse_detail_full_text("數位發展部", body);
        assert!(text.contains("臺灣主權AI訓練語料庫"));
        assert!(text.contains("22億Tokens"));
        assert!(!text.contains("附件下載"));
        assert!(!text.contains("公告訊息"));
    }

    #[test]
    fn extracts_generic_article_text_for_sources_without_a_custom_selector() {
        let body = format!(
            "<html><body><nav>導覽</nav><article><p>{}</p><p>全文結尾</p></article></body></html>",
            "新聞內容".repeat(30)
        );
        let full_text = parse_detail_full_text("行政院", &body);
        assert!(full_text.starts_with("新聞內容"));
        assert!(full_text.ends_with("全文結尾"));
        assert!(!full_text.contains("導覽"));
    }

    #[test]
    fn fsc_rss_keeps_previews_for_detail_fetching() {
        let source = crate::scraper::catalog::find_source("金管會").unwrap();
        for (text, complete) in [
            ("公告摘要", false),
            ("壹、公開發行公司等動態 貳、證券投資信託基金案件 參、公告。 聯絡單位：證券期貨局發行組 聯絡電話：(02)1234-5678", true),
            (
                "公告內容… 聯絡單位：銀行局 聯絡電話：02 本會民意信箱",
                false,
            ),
            (
                "公告內容。 聯絡單位：銀行局 聯絡電話：02 本會民意信箱",
                true,
            ),
            (
                "壹、公開發行公司等動態 貳、證券投資信託基金案件 二、解除申報生效案：無。",
                true,
            ),
        ] {
            let feed = format!("<rss><channel><item><title>證券期貨局每日新聞</title><link>https://www.fsc.gov.tw/ch/home.jsp</link><description>{text}</description><pubDate>2026-12-22</pubDate></item></channel></rss>");
            let items = parse_route("金管會", &source.routes[0], &feed).unwrap();
            assert_eq!(items[0].full_text, if complete { text } else { "" });
        }
    }

    #[test]
    fn moea_official_rss_description_is_complete_full_text() {
        let mut rss_route = route("moea-rss-full-text");
        rss_route.kind = "rss".into();
        rss_route.url =
            "https://www.moea.gov.tw/Mns/populace/news/NewsRSSdetail.aspx?Kind=1".into();
        let items = parse_route(
            "經濟部",
            &rss_route,
            r#"<rss><channel><item><title>經濟部新聞</title><link>https://www.moea.gov.tw/news/1</link><description><![CDATA[第一段完整內文。

第二段完整內文。]]></description><pubDate>Thu, 17 Sep 2026 09:15:00 GMT</pubDate><dc:rights xmlns:dc="urn:dc">版權來自：經濟部產業技術司</dc:rights></item></channel></rss>"#,
        )
        .unwrap();

        assert_eq!(items.len(), 1);
        assert_eq!(items[0].summary, "第一段完整內文。 第二段完整內文。");
        assert_eq!(items[0].full_text, items[0].summary);
        assert_eq!(items[0].department, "經濟部／產業技術司");
    }
}
