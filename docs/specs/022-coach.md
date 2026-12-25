---
status: done
---

# Coach

Ask Claude about your training and get an answer that knows your plan, your data and you.

## Behaviour

Chat
- Opens from Training, with the week shown there: the question names it unless it is this one. It needs the key from spec 012; without one it says so and leads to Settings.
- The result of an amber or red morning (015) opens a new chat with a question that names the reason.
- Above the empty field are ready questions that fit the moment, such as "Review my week", "Is tomorrow too much?", "I have less time this week". A tap puts the question in the field; nothing is sent without Send.
- From Sunday 18:00 through Monday Health shows "Review the week with the coach", until that week was reviewed or the line is dismissed. It counts as reviewed once a question begun as "Review my week" is answered in that time.
- The answer appears as a whole, in the language of the question. The question can be cancelled while waiting. Without an answer it stays open, to be asked again or replaced by the next one. Leaving the chat keeps the request running; if Android ends the app, the question stays and can be sent again. Offline and errors as in spec 012.
- An answer, or the failure of one, that comes while its conversation is not on screen is marked with a dot on the training card, on Coach in Training and in the list of conversations, until that conversation is opened. The chat opens with the latest such one, except to review the week.

What Claude gets
- Only with a question: the plan from four weeks back to its end, what was done (019), how this week adapts (020), sleep, HRV, resting heart rate, load, check-ins with tags and notes, weight trend, calories, goal, the calories for this week's training whether accepted or only suggested (021), habits of the last four weeks, the habits to avoid (025) with goal, marks, streak and days since, named as such, and the page about you. All as numbers and words from Hugin's own calculations, so Claude does not work out sums itself.
- For older days it can ask Hugin for a period, which is sent without another tap. The answer names what was looked up.
- A further question sends the whole conversation again, with what became of its proposals. Whatever is sent is named in the list of spec 012.
- Never sent: keys, name, location, photos, single foods. The user agreed to it as in spec 012, and a new conversation says in one sentence that health data is sent.

The page about you, titled "What the coach knows about you"
- One text of at most 4,000 characters in Settings and in the chat's menu: injuries, how you like to train, what the races mean. You can edit it at any time.
- The coach can propose a line to add or replace. It is only saved when accepted.

Conversations
- Each starts empty, with fresh data and the page about you. Old ones are in a list, can be continued, with fresh data, and deleted after a confirmation.
- They and the page about you are part of the export.

How it answers
- Short, with the numbers it relies on. It says when data is missing instead of guessing.
- It never diagnoses. With lasting or strong pain, or signs of illness, it advises rest and a doctor.

Model and costs
- "Advanced" in the settings of Claude has a model for the coach of its own: Opus 5.6 as default, Sonnet 5.6 or Haiku 5.5. If the workspace does not allow Opus 5.6, the error says so and offers Sonnet.
- Each conversation shows what it cost, and the costs in Settings include it. One that has grown until the next question costs clearly more than a new one suggests to start anew.

## Acceptance

- [x] A review of a real week names the right numbers and what stands out.
- [x] No plan, no Garmin data, no check-ins, offline and a refused request each give something sensible.
- [x] Nothing leaves the phone before Send, and no question or answer appears in a log.
- [x] Rust tests cover what is put together for a question, looking up a period, and reading answers: complete, refused, cut off, invalid.

## Out of scope

- Changing anything (023). Voice, photos, searching the web, messages by itself, answers shown word by word.

## Design

- Derived. A new crate `coach` owns conversations and the page about you; `bridge` hands it what the other modules return. The instructions for Claude are in the public repository and hold nothing personal.
