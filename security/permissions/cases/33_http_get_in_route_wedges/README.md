# 33_http_get_in_route_wedges

`http_get` is synchronous and runs inside the request's interpreter slot. While it is in flight the slot is held, the per-request fuel/deadline cannot interrupt a blocking call, and on a one-core box the whole server stops answering: a second request to an unrelated route times out. A route that calls itself deadlocks outright. The client's own timeout is 30 s (midad-net TIMEOUT), so one slow third party stalls the server for up to 30 s per request.
