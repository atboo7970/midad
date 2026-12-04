// The same two routes in Node's http module, one process (what `node server.js`
// gives you without a cluster). usage: node servers.js PORT
const http = require('http');
http.createServer((req, res) => {
  const u = new URL(req.url, 'http://x');
  res.setHeader('content-type', 'application/json');
  if (u.pathname.startsWith('/links/')) {
    const id = u.pathname.split('/')[2];
    const q = u.searchParams.get('q');
    res.end(JSON.stringify(id + '|' + q + '|0'));
  } else if (u.pathname === '/big') {
    const xs = [];
    for (let i = 0; i < 500; i++) xs.push({ id: i, name: 'item-' + i, price: 1.5, tags: ['a', 'b'], ok: true });
    res.end(JSON.stringify(xs));
  } else {
    res.statusCode = 404;
    res.end('null');
  }
}).listen(parseInt(process.argv[2], 10), '127.0.0.1');
