//! The HTTP client of the Personal API (`docs/garmin-api.md`).

use std::fmt;
use std::time::Duration;

use serde_json::Value;
use ureq::Agent;
use ureq::http::Response;

use crate::Failure;
use crate::paging::{LIMIT, Next, Paging};
use crate::plan::{Kind, Range};
use crate::record::{list, records};

const HOST: &str = match TEST_HOST {
    Some(host) => host,
    None => "https://personal.connectapi.garmin.com",
};
/// `tools/fake-garmin.py`, for a debug build with `HUGIN_GARMIN_HOST` set. A release build ignores it.
const TEST_HOST: Option<&str> = if cfg!(debug_assertions) {
    option_env!("HUGIN_GARMIN_HOST")
} else {
    None
};

/// A token is valid for 24 hours. The hour less covers a sync that takes long.
const TOKEN_LIFE: i64 = 23 * 3_600_000;

/// The caller keeps it, encrypted like the key, and hands it to the next [`Client`].
#[derive(Clone, PartialEq)]
pub struct Token {
    pub jwt: String,
    /// UTC milliseconds.
    pub expires_at: i64,
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Token")
    }
}

/// One key's access to Garmin, for one sync or one step of the import.
pub struct Client {
    agent: Agent,
    key: String,
    token: Option<Token>,
    now: i64,
    pause: fn(),
}

impl Client {
    /// `pause` is called before each request, for another client may just have sent one. See
    /// [`crate::PAUSE`].
    pub fn new(key: &str, token: Option<Token>, now: i64, pause: fn()) -> Self {
        let config = Agent::config_builder()
            .https_only(TEST_HOST.is_none())
            .http_status_as_error(false)
            // A redirect would be a sign-in page, not data.
            .max_redirects(0)
            .max_redirects_will_error(false)
            .user_agent("Hugin")
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_global(Some(Duration::from_secs(60)));
        Self {
            agent: config.build().new_agent(),
            key: key.trim().to_owned(),
            token,
            now,
            pause,
        }
    }

    /// The token to keep, also after a failure. None when there is none that works.
    pub fn token(&self) -> Option<&Token> {
        self.token.as_ref()
    }

    /// Exchanges the key for a new token.
    pub(crate) fn sign_in(&mut self) -> Result<(), Failure> {
        self.token = None;
        // What cannot be sent in a header cannot be a key.
        if !is_visible_ascii(&self.key) {
            return Err(Failure::KeyRejected);
        }
        (self.pause)();
        let request = self
            .agent
            .post(format!(
                "{HOST}/personalapitoken-service/personal-api/personal-api-key/token"
            ))
            .header("Authorization", format!("ApiKey {}", self.key));
        let answer = self.read(request.send_empty())?;
        self.token = Some(Token {
            jwt: jwt(&answer).ok_or(Failure::NotAnswering)?,
            expires_at: self.now + TOKEN_LIFE,
        });
        Ok(())
    }

    /// The records of a range that one request may ask for; activities page by page.
    pub(crate) fn fetch(&mut self, kind: Kind, range: Range) -> Result<Vec<Value>, Failure> {
        let Range { from, to } = range;
        let days = format!("startDate={from}&endDate={to}");
        match kind {
            Kind::Daily => {
                let path = format!("/usersummary-service/v2/dailysummaries?{days}");
                records(&self.get(&path)?, "data")
            }
            Kind::Sleep => {
                let path = format!("/sleep-service/sleep/dailySleepSummariesByDate?{days}");
                records(&self.get(&path)?, "data")
            }
            Kind::Hrv => {
                let path = format!("/hrv-service/hrv/daily/{from}/{to}");
                records(&self.get(&path)?, "hrvSummaries")
            }
            Kind::Activities => self.pages(range, Paging::default()),
        }
    }

    /// The activities of a range again, given those fetched, once it is sure that none is left out.
    pub(crate) fn confirm(
        &mut self,
        range: Range,
        fetched: Vec<Value>,
    ) -> Result<Vec<Value>, Failure> {
        self.pages(range, Paging::confirm(fetched))
    }

    fn pages(&mut self, range: Range, mut paging: Paging) -> Result<Vec<Value>, Failure> {
        let Range { from, to } = range;
        loop {
            let path = format!(
                "/activitylist-service/activities/search/activities?startDate={from}&endDate={to}&start={}&limit={LIMIT}",
                paging.start()
            );
            match paging.add(list(&self.get(&path)?, "activities")?)? {
                Next::Page(next) => paging = next,
                Next::Whole(activities) => return Ok(activities),
            }
        }
    }

    fn get(&mut self, path: &str) -> Result<String, Failure> {
        // Only a token from before can be refused without the key being wrong.
        let kept = self.token.as_ref().is_some_and(|t| t.expires_at > self.now);
        if !kept {
            self.sign_in()?;
        }
        match self.get_with_token(path) {
            Err(Failure::KeyRejected) if kept => {
                self.sign_in()?;
                self.get_with_token(path)
            }
            answer => answer,
        }
    }

    fn get_with_token(&mut self, path: &str) -> Result<String, Failure> {
        (self.pause)();
        let jwt = self.token.as_ref().map_or("", |t| &t.jwt);
        let request = self
            .agent
            .get(format!("{HOST}{path}"))
            .header("Authorization", format!("Bearer {jwt}"));
        let answer = self.read(request.call());
        if answer == Err(Failure::KeyRejected) {
            self.token = None;
        }
        answer
    }

    fn read(&self, response: Result<Response<ureq::Body>, ureq::Error>) -> Result<String, Failure> {
        let mut response = response.map_err(|e| Failure::of_transport(&e))?;
        let retry_after = response.headers().get("Retry-After");
        let retry_after = retry_after.and_then(|v| v.to_str().ok());
        if let Some(failure) = Failure::of_status(response.status().as_u16(), retry_after, self.now)
        {
            return Err(failure);
        }
        let body = response.body_mut().with_config().limit(50 << 20);
        body.read_to_string().map_err(|e| Failure::of_transport(&e))
    }
}

/// The bare token, or None for anything else, such as the sign-in page of a hotel's network.
pub(crate) fn jwt(answer: &str) -> Option<String> {
    let jwt = answer.trim().trim_matches('"');
    (is_visible_ascii(jwt) && jwt.split('.').count() == 3).then(|| jwt.to_owned())
}

fn is_visible_ascii(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_graphic())
}
