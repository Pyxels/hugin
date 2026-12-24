//! What Claude may ask Hugin for before it answers. Each call is checked like something typed.

use jiff::civil::Date;
use serde_json::{Value, json};

/// The longest period of one look-up.
const MOST_DAYS: i32 = 92;

const LOOK_UP: &str = "look_up_period";

/// Both days are part of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Period {
    pub from: Date,
    pub to: Date,
}

/// A conversation keeps those it began with, so a name and its fields never change their meaning.
pub(crate) fn tools() -> Value {
    json!([
        {
            "name": LOOK_UP,
            "description": format!(
                "Returns what Hugin recorded in a period of the past: for each week the plan \
                 against what was done with its sums, for each day sleep, HRV, resting heart rate, \
                 check-ins and calories, and the averages of both. The last four weeks are already \
                 in the conversation. A period has at most {MOST_DAYS} days; ask for several at \
                 once if you need more."
            ),
            "input_schema": {
                "type": "object",
                "properties": {
                    "from": {"type": "string", "description": "The first day, as YYYY-MM-DD."},
                    "to": {"type": "string", "description": "The last day, as YYYY-MM-DD."},
                },
                "required": ["from", "to"],
                "additionalProperties": false,
            },
        },
    ])
}

/// The period a call asks for, or what to tell Claude is wrong with it.
pub(crate) fn read(name: &str, input: &Value, today: Date) -> Result<Period, String> {
    if name != LOOK_UP {
        return Err("There is no such tool.".to_owned());
    }
    let day = |name: &str| {
        let day = input[name].as_str().and_then(|day| day.parse().ok());
        day.ok_or_else(|| format!("{name} is not a day such as {today}."))
    };
    let (from, to): (Date, Date) = (day("from")?, day("to")?);
    if from > to {
        return Err("from is after to.".to_owned());
    }
    if from > today {
        return Err("The period is in the future. The plan is in the conversation.".to_owned());
    }
    let to = to.min(today);
    if (to - from).get_days() >= MOST_DAYS {
        return Err(format!("The period has more than {MOST_DAYS} days."));
    }
    Ok(Period { from, to })
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    const TODAY: Date = date(2026, 12, 20);

    fn look_up(from: &str, to: &str) -> Result<Period, String> {
        read(LOOK_UP, &json!({"from": from, "to": to}), TODAY)
    }

    #[test]
    fn a_period_ends_today_and_has_a_limit() {
        let period = |from, to| Ok(Period { from, to });
        let from = date(2026, 9, 20);
        assert_eq!(look_up("2026-09-20", "2026-12-20"), period(from, TODAY));
        assert_eq!(look_up("2026-09-20", "2027-02-01"), period(from, TODAY));
        assert_eq!(look_up("2026-12-20", "2026-12-20"), period(TODAY, TODAY));
        assert!(look_up("2026-09-19", "2026-12-20").is_err());
        assert!(look_up("2026-12-02", "2026-12-01").is_err());
        assert!(look_up("2026-12-21", "2026-12-22").is_err());
        assert!(look_up("last May", "2026-12-01").is_err());
        assert!(read(LOOK_UP, &json!({}), TODAY).is_err());
        assert!(read("delete_plan", &json!({}), TODAY).is_err());
    }
}
