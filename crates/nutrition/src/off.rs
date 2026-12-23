//! The HTTP client of Open Food Facts. A request holds nothing but the app's name and version, and
//! a code or a search text. The service allows 15 products and 10 searches a minute, and no search
//! while typing: ask only when the user does.

use std::time::Duration;

use serde_json::{Value, json};
use ureq::http::Response;
use ureq::{Agent, Body, Error};

use crate::code::Code;
use crate::record::{Hit, Record, hits, record};

const PRODUCT: &str = "https://world.openfoodfacts.org/api/v3.6/product";
const FIELDS: &str = "product_name,product_name_de,brands,product_quantity_unit,\
    serving_quantity,serving_quantity_unit,nutrition,additives_tags,categories_tags";

/// Open Food Facts has its text search in a service of its own.
const SEARCH: &str = "https://search.openfoodfacts.org/search";
const HITS: u32 = 25;

/// Why there is no answer. None of it holds the code, the search text or an answer.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum Failure {
    #[error("no connection")]
    Offline,
    #[error("too many requests")]
    TooManyRequests,
    #[error("Open Food Facts does not answer as expected")]
    Down,
}

/// The products of Open Food Facts that match `text`, none for a text without a word. `version`
/// is the app's.
pub fn search(version: &str, text: &str) -> Result<Vec<Hit>, Failure> {
    let words = plain(text);
    if words.is_empty() {
        return Ok(Vec::new());
    }
    let query = json!({
        "q": words,
        "langs": ["de", "en"],
        "page_size": HITS,
        "fields": ["code", "product_name", "product_name_de", "brands", "quantity"],
    });
    let request = agent(version)
        .post(SEARCH)
        .header("Content-Type", "application/json");
    let (status, answer) = read(request.send(query.to_string()))?;
    match status {
        200 => hits(&answer).ok_or(Failure::Down),
        _ => Err(Failure::Down),
    }
}

/// None if Open Food Facts does not have the product.
pub(crate) fn product(version: &str, code: &Code) -> Result<Option<Record>, Failure> {
    let request = agent(version).get(format!("{PRODUCT}/{code}?fields={FIELDS}"));
    let (status, answer) = read(request.call())?;
    product_in(status, &answer)
}

fn product_in(status: u16, answer: &Value) -> Result<Option<Record>, Failure> {
    match (status, answer["result"]["id"].as_str()) {
        (200, _) if answer["product"].is_object() => Ok(Some(record(&answer["product"]))),
        // The second is no food, but cosmetics or the like.
        (404, Some("product_not_found" | "product_found_with_a_different_product_type")) => {
            Ok(None)
        }
        _ => Err(Failure::Down),
    }
}

/// Only words: signs, AND, OR and NOT are a query language there.
fn plain(text: &str) -> String {
    let text = text.to_lowercase();
    let words = text.split(|c: char| !c.is_alphanumeric());
    let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
    words.join(" ")
}

fn agent(version: &str) -> Agent {
    let config = Agent::config_builder()
        .https_only(true)
        .http_status_as_error(false)
        .max_redirects(0)
        .max_redirects_will_error(false)
        .user_agent(format!("Hugin/{version}"))
        // Someone stands in a shop and waits.
        .timeout_connect(Some(Duration::from_secs(5)))
        .timeout_global(Some(Duration::from_secs(15)));
    config.build().new_agent()
}

fn read(response: Result<Response<Body>, Error>) -> Result<(u16, Value), Failure> {
    let mut response = response.map_err(|e| of_transport(&e))?;
    let status = response.status().as_u16();
    if status == 429 {
        return Err(Failure::TooManyRequests);
    }
    let body = response.body_mut().with_config().limit(5 << 20);
    let text = body.read_to_string().map_err(|e| of_transport(&e))?;
    let answer = serde_json::from_str(&text).map_err(|_| Failure::Down)?;
    Ok((status, answer))
}

fn of_transport(error: &Error) -> Failure {
    use std::io::ErrorKind;
    use ureq::Timeout;
    match error {
        // How TLS reports a certificate it does not trust.
        Error::Io(e) if e.kind() == ErrorKind::InvalidData => Failure::Down,
        Error::Io(_)
        | Error::HostNotFound
        | Error::ConnectionFailed
        | Error::Timeout(Timeout::Resolve | Timeout::Connect) => Failure::Offline,
        _ => Failure::Down,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_clear_answer_means_that_there_is_no_such_product() {
        let unknown = json!({"result": {"id": "product_not_found"}});
        assert_eq!(product_in(404, &unknown), Ok(None));
        let shampoo = json!({"result": {"id": "product_found_with_a_different_product_type"}});
        assert_eq!(product_in(404, &shampoo), Ok(None));

        assert_eq!(product_in(404, &json!({})), Err(Failure::Down));
        assert_eq!(product_in(503, &unknown), Err(Failure::Down));
        assert_eq!(product_in(200, &json!({})), Err(Failure::Down));
        assert!(matches!(
            product_in(200, &json!({"product": {}})),
            Ok(Some(_))
        ));
    }

    #[test]
    fn a_search_text_is_no_query_language() {
        assert_eq!(
            plain(r#" Müsli "Nuss" NOT brands:x* 3,5 % "#),
            "müsli nuss not brands x 3 5"
        );
        assert_eq!(plain("(*)"), "");
    }
}
