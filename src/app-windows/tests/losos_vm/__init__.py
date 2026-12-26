"""What losos-vm.py is made of."""

import time


def log(text):
    print(f"[{time.strftime('%H:%M:%S')}] {text}", flush=True)
