// Serve one dynamic route, the same route as routes.md and routes.go.
const http = require("http");

const port = parseInt(process.argv[2] || "8080", 10);

const server = http.createServer((req, res) => {
  const u = new URL(req.url, "http://127.0.0.1");
  const id = u.pathname.replace(/^\/k\//, "");
  const q = u.searchParams.get("q") || "";
  // The midad route answers a JSON string, so this writes the same bytes.
  res.writeHead(200, { "content-type": "application/json" });
  res.end(JSON.stringify(id + "|" + q));
});

server.listen(port, "127.0.0.1");
