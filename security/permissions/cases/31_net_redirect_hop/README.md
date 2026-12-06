# 31_net_redirect_hop

http_get follows up to three redirects and re-checks the net grant on every hop: a granted host that answers 302 to 169.254.169.254 is refused with R0001 instead of being contacted. A compiled binary refuses every private address outright, since it has no grant list.
