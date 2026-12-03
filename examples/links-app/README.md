# links-app

A second app on [midad-web](../../lib/midad-web). Notes was the app the framework
was written for; this one has a different shape on purpose:

- it answers with a **redirect** (`302` and a `location` header), not JSON
- it **generates** an identifier instead of accepting one
- it **counts** something, so state changes on a read

If the framework only fit the app it was written for, this is where it would
show. It did not: the routes are still four lines each, and the only new code is
the model in `lib/store.md`.

    cd examples/links-app
    midad run .

    curl -s -X POST 127.0.0.1:8797/links -d '{"url":"https://example.com/a"}'
    # {"code":"2","hits":0,"id":1,"url":"https://example.com/a"}
    curl -s -o /dev/null -w '%{http_code} %{redirect_url}\n' 127.0.0.1:8797/2
    # 302 https://example.com/a
    curl -s 127.0.0.1:8797/links/2/stats
    # {"code":"2","hits":1,"url":"https://example.com/a"}
    curl -s 127.0.0.1:8797/links
    curl -s 127.0.0.1:8797/

A URL that is not `http://` or `https://` is refused with the framework's
wording, and a code that does not exist answers `404 {"error": "link not found"}`.

## Layout

    main.md        routes only
    lib/store.md   links, codes and hit counts
    lib/web/       midad-web, vendored

## The wart

`lib/web/` is a copy of `lib/midad-web/`, and so is `examples/notes-app/lib/web/`.
Three copies of the same four files, because midad has no package manager and an
import that climbs out of the project directory is warned about (`W002`) for a
good reason: a project that imports from outside itself does not travel. Vendoring
is the honest answer until there is one.
