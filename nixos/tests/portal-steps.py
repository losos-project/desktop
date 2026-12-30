# The steps of portal-machine.nix: when one fails, the log says what the
# machines and the relay did.
import contextlib


def diagnose():
    print(host.execute("journalctl -b --no-pager -n 150 -u losos-service-machine-app")[1])
    print(host.execute("journalctl -b --no-pager -n 40 -u 'losos-portal-home@*' -u 'losos-portal-media@*'")[1])
    print(host.execute("journalctl -b --no-pager -n 120 -u losos-portal-relay -u losos-service-machine-sys-portal")[1])


@contextlib.contextmanager
def step(name):
    with subtest(name):
        try:
            yield
        except Exception:
            diagnose()
            raise
