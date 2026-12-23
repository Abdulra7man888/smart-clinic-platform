# Performance & Concurrency Load Tests (`k6`)

Reproducible load and concurrency benchmarks for the Smart Clinic & Telemedicine Platform (`clinic-api` → PgBouncer transaction pool → PostgreSQL 16 `NOBYPASSRLS` RLS + Redis 7).

## 1. Sustained Mixed Read/Auth Load (`api-load.js`)
Ramps to **50 concurrent virtual users** over 40s exercising:
- `GET /api/v1/discovery/doctors` (public discovery)
- `GET /api/v1/discovery/doctors/{id}/slots` (DST-safe sweep-line + Redis 20s slot cache)
- `GET /api/v1/admin/analytics/kpis` (authenticated `RlsDb` clinic-timezone aggregation)
- `GET /api/v1/admin/audit-logs?limit=25` (keyset cursor `O(log N + K)` over monthly partitions)

```powershell
docker run --rm --add-host=host.docker.internal:host-gateway `
  -v "${PWD}/scripts/load-test:/scripts:ro" `
  -e API_BASE_URL=http://host.docker.internal:8080/api/v1 `
  grafana/k6 run /scripts/api-load.js
```

## 2. 50× Concurrent Double-Booking Contention Proof (`booking-contention.js`)
Fires **50 simultaneous booking requests** targeting the **exact same doctor, branch, and slot timestamp** to prove PostgreSQL 16 GiST exclusion (`EXCLUDE USING gist`) enforces zero double-bookings:
- `booking_created_201 == 1`
- `booking_server_error_5xx == 0`
- All remaining contenders receive clean `409 Conflict` (`SLOT_CONFLICT` with `suggested_slots`).

```powershell
docker run --rm --add-host=host.docker.internal:host-gateway `
  -v "${PWD}/scripts/load-test:/scripts:ro" `
  -e API_BASE_URL=http://host.docker.internal:8080/api/v1 `
  grafana/k6 run /scripts/booking-contention.js
```
