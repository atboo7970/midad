# 33_http_get_in_route_wedges

A route that calls out to a slow host used to wedge the server: `http_get` is synchronous, it ran while the request held its interpreter slot, and the per-request deadline was checked between interpreter steps, so nothing could interrupt it. One slow third party held the slot for the client's own 30 s timeout, and a route that called back into the same server deadlocked outright.

Fixed in 0.2.2: the call now waits no longer than the request budget, so the slot comes back and every other request keeps being answered. This case calls the server from inside one of its own handlers and then asks an unrelated route for an answer.
