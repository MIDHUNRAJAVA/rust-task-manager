# Task Manager

A small full-stack task app: a Rust API with email 2FA, admin/staff roles and per-user caching, and a React frontend.

- **Backend:** Rust, Axum, SQLx, PostgreSQL, Redis, JWT, Argon2 (`backend/`)
- **Frontend:** React, Vite, TypeScript (`frontend/`)

## Requirements

Rust stable, Node.js 20+ and Docker with Compose.

## Backend setup

```bash
docker compose up -d --wait        # Postgres on 5434, Redis on 6380
cd backend
cp .env.example .env
cargo run                          # http://127.0.0.1:8000
```

**Migrations** are in `backend/migrations` and run automatically when the API starts. To run them by hand instead, use `sqlx migrate run` (from `sqlx-cli`) in `backend/`.

## Frontend setup

```bash
cd frontend
npm install
npm run dev                        # http://localhost:5173
```

The dev server forwards `/api/*` to the backend, so no CORS setup is needed. Set `API_PROXY_TARGET` in `frontend/.env` only if the backend runs somewhere else.

## Seed users

Click **Create demo users** on the login page, or run `curl -X POST http://127.0.0.1:8000/seed/users`.

| User | Email | Password | Role |
|---|---|---|---|
| Admin | admin@example.com | `SEED_ADMIN_PASSWORD` in `backend/.env` | admin |
| James Bond | jamesbond@example.com | `SEED_STAFF_PASSWORD` in `backend/.env` | staff |

## Validate in the browser

1. Click **Create demo users**, then log in as Admin.
2. Click **Fill code from email log**, then **Verify**.
3. Create 5 tasks. Tick 3 of them and assign them to James Bond.
4. Log out, then log in as James Bond the same way. Exactly 3 tasks appear, with a cache miss.
5. Click **Refresh**. The same tasks now come from the cache.
6. Use **Try to create a task**. The API answers 403 and the page explains why.

To start again with an empty database: `docker compose down -v`.

## Validate with curl

```bash
API=http://127.0.0.1:8000
curl -s -X POST $API/seed/users
# 1. Log in: returns login_challenge_id, not a JWT
curl -s $API/auth/login -H 'Content-Type: application/json' -d '{"email":"jamesbond@example.com","password":"<password>"}'
# 2. Read the code (also printed in the API console)
curl -s "$API/dev/email-logs/latest?email=jamesbond@example.com"
# 3. Exchange it for a JWT
curl -s $API/auth/verify-2fa -H 'Content-Type: application/json' -d '{"login_challenge_id":"<id>","code":"<code>"}'
# 4. Run twice: cache.hit is false, then true
curl -s $API/tasks/view-my-tasks -H "Authorization: Bearer <token>"
```

## Validate with Swagger

Open http://127.0.0.1:8000/docs while the API is running (the page loads Swagger UI from a CDN, so it needs internet access). Run `/seed/users`, `/auth/login`, `/dev/email-logs/latest` and `/auth/verify-2fa` in that order, then click **Authorize** and paste the `access_token`. The raw OpenAPI file is at `/openapi.json`.

## Validate with Bruno

Open the `bruno/` folder in Bruno, choose the **Local** environment and run the collection. It covers every endpoint in workflow order and passes IDs, codes and tokens between requests automatically.

## API

| Endpoint | Purpose |
|---|---|
| `POST /seed/users` | Create Admin and James Bond (development only) |
| `POST /auth/login` | Check the password, create a 2FA challenge, send the code |
| `GET /dev/email-logs/latest` | Latest code, with optional `?email=` (development only) |
| `POST /auth/verify-2fa` | Exchange the code for a JWT |
| `GET /tasks` | List all tasks (admin). Added to the assignment's list so the admin screen keeps its history |
| `POST /tasks` | Create a task (admin) |
| `POST /tasks/assign` | Assign tasks: `{"task_ids": [...], "assignee_email": "..."}` (admin) |
| `GET /tasks/view-my-tasks` | The caller's tasks, with cache metadata |

## Final response

`GET /tasks/view-my-tasks` as James Bond, first call:

```json
{
  "user": {
    "email": "jamesbond@example.com",
    "role": "staff"
  },
  "tasks": [
    {
      "id": "0dfb5be0-d9dc-4f0c-8479-ef12a44d3fe4",
      "title": "Prepare mission brief",
      "status": "todo",
      "priority": "high",
      "assigned_to": "jamesbond@example.com"
    },
    {
      "id": "414e0f05-031e-410e-95da-7903a75e7f52",
      "title": "Check equipment",
      "status": "todo",
      "priority": "medium",
      "assigned_to": "jamesbond@example.com"
    },
    {
      "id": "fddae999-1cc1-4408-823f-ae2c071bb607",
      "title": "Book travel",
      "status": "todo",
      "priority": "low",
      "assigned_to": "jamesbond@example.com"
    }
  ],
  "summary": {
    "total_assigned_tasks": 3
  },
  "cache": {
    "hit": false
  }
}
```

The second call returns the same body with `"cache": {"hit": true}`.

## Tests

```bash
cd backend && cargo test           # needs Postgres and Redis running
cd frontend && npm test
```

`backend/tests/workflow.rs` follows the assignment's 11 steps. Each backend test gets its own temporary database.

## Design notes

- **2FA:** codes expire after 5 minutes and work once. Postgres stores only an Argon2 hash of the code. Email is simulated: in development the code is printed to the console and kept in Redis until it expires.
- **Cache:** one Redis key per user with a 60-second TTL. Assigning tasks clears the cache of the new and the previous assignee. If Redis is down, tasks are read from the database.
- **Known limits:** there is no limit on 2FA attempts.
- **Development only:** set `ENABLE_DEV_ENDPOINTS=false` outside local development to turn off the seed and email log endpoints.

## Screenshots

Admin assigns 3 of 5 tasks:

![Admin assigns tasks](docs/screenshots/admin-assign.jpg)

James Bond sees his 3 tasks:

![Staff task list](docs/screenshots/staff-tasks.jpg)

The 2FA check, where a code can be used only once:

![2FA verification code](docs/screenshots/code-verify-2fa.jpg)
