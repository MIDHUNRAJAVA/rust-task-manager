# AI usage

## Tools used

Claude Code (Anthropic), running several agents in parallel.

## What the AI did

- Read the assignment and turned it into a checklist.
- Wrote the backend, the frontend, the migration, the tests and the documentation.
- Ran the tests and went through the workflow.

## Decisions made by the candidate

- React with Vite, Axum, PostgreSQL in Docker Compose, and Redis with a TTL.
- Keep to what the assignment lists. A task update endpoint and three packages were removed for this reason.
- Add `GET /tasks`, which the assignment does not list, so the admin keeps the task history after logging in again.
- Limit CPU and memory use so that the project runs on a 16 GB laptop.

- Ask for a critical review before submitting, and have the problems it found fixed. These included unlimited 2FA attempts and case-sensitive login emails.

## What was manually changed

No code was edited by hand. The candidate directed the work, tested the app and asked for changes, and the AI made them. For example, the candidate noticed that the admin lost the task history after logging in again, which led to `GET /tasks`.
