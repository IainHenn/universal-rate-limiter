CREATE TYPE http_method AS ENUM ('GET', 'POST', 'PUT', 'PATCH', 'DELETE');

CREATE TABLE limits (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    application_name TEXT NOT NULL,
    route_name TEXT NOT NULL,
    method_name http_method NOT NULL,
    refill_rate REAL NOT NULL,
    tokens_remaining REAL NOT NULL,
    last_updated TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT limits_unique_route UNIQUE (application_name, route_name, method_name)
);