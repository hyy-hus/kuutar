# Deployment and container settings

The server runs as a Scaleway Serverless Container: one for staging (project Kuutar-staging) and one for production (project Kuutar). The deploy workflow (`.github/workflows/deploy.yml`) only changes the image. Every setting below lives in Scaleway and is changed by hand.

This file lists the setting **names** and where their values come from. Never put values here.

## Changing a container's settings safely

`scw container container update` replaces the **whole** set of plain variables when you pass `environment-variables.*`, and the **whole** set of secrets when you pass `secret-environment-variables.*`. This happens even though the API documentation says unspecified secrets are kept. On 2026-12-17 production went down for about half an hour, because adding two secrets removed `DATABASE_URL`.

1. Dump the container first: `scw container container get <id> -o json`. Plain values are readable. Secrets come back only as hashes and **cannot be read back**.
2. Have the value of every secret at hand before you start (see the table below for where each one lives).
3. Send the complete set in one update: every plain variable if you change any, and every secret if you change any.
4. Wait for the status to become `ready`, then check `/health` and a call that reads the database (for example `/resources`).
5. Never try out CLI behaviour on production. Use a throwaway container.

## Required settings

A `Config` field (`server/src/config.rs`) without a default and not an `Option` is required, and the server exits at startup without it. Add a new required setting to **both containers** before merging the change, and add it to the tables below.

### Production

| Name | Kind | Where the value comes from |
| --- | --- | --- |
| `DATABASE_URL` | secret | `postgres://kuutar:…@<hyy-shared-pg endpoint>/kuutar?sslmode=require`; password `PG_KUUTAR_PASSWORD` in `.env.shared-pg` |
| `TEM_SECRET_KEY` | secret | IAM application `kuutar-tem-read` (policy `TransactionalEmailEmailReadOnly` on the Kuutar project); make a new API key if lost |
| `TEM_PROJECT_ID` | secret | ID of the Kuutar project |
| `JWT_SECRET` | plain (should be a secret) | Random; changing it signs everyone out |
| `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY` | plain (should be secrets) | Scaleway API key with Object Storage access |
| `S3_BUCKET_NAME`, `S3_ENDPOINT`, `S3_REGION` | plain | Contracts bucket |
| `SMTP_HOST`, `SMTP_PORT`, `SMTP_TLS`, `SMTP_USERNAME`, `SMTP_PASSWORD`, `SMTP_FROM_EMAIL` | plain (password should be a secret) | Scaleway TEM SMTP credentials |
| `APP_BASE_URL`, `APP_NAME`, `BIND_ADDR` | plain | `https://varaus.hyy.fi`, the app name, `0.0.0.0:<port>` |
| `SEED_ADMIN_EMAIL`, `SEED_ADMIN_PASSWORD` | plain | First admin account |
| `RESEND_API_KEY`, `RESEND_FROM_EMAIL` | plain | Unused leftovers. The server no longer reads them. |

### Staging

| Name | Kind |
| --- | --- |
| `DATABASE_URL`, `JWT_SECRET`, `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, `SEED_ADMIN_PASSWORD` | secret |
| `BIND_ADDR`, `SEED_ADMIN_EMAIL`, `S3_BUCKET_NAME` (`kuutar-staging-contracts`), `APP_BASE_URL`, `APP_NAME` | plain |

Staging has no SMTP or TEM settings: it sends no email.

### Optional

Settings with defaults or `Option` types (Outlook/Graph, `TEM_REGION`, `TEM_API_URL`, timeouts and pool sizes) are left unset unless the feature needs them. See `server/src/config.rs`.
