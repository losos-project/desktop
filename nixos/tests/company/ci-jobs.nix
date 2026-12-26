# The company test's Mesh CI jobs (../company.nix), which box.nix's stand-in
# hands out.
''
  def ci_job(job_id, *steps):
      """Hands the desktop a Mesh CI job and returns its reports once it
      reported how it ended."""
      job = {
          "id": job_id,
          "name": f"Fleet / {job_id}",
          "timeoutSecs": 600,
          "payload": {"desktop": "desktop", "steps": list(steps)},
      }
      box.succeed(f"echo {shlex.quote(json.dumps(job))} > /var/lib/fake-ci/queued.json.new")
      box.succeed("mv /var/lib/fake-ci/queued.json.new /var/lib/fake-ci/queued.json")
      box.wait_until_succeeds(
          f"grep -h '\"id\": *\"{job_id}\"' /var/lib/fake-ci/reports.jsonl | grep -q state",
          timeout=180,
      )
      lines = box.succeed("cat /var/lib/fake-ci/reports.jsonl").splitlines()
      return [r for r in map(json.loads, lines) if r["id"] == job_id]

  with subtest("the company's Mesh CI jobs run fixed steps here, and nothing else"):
      desktop.wait_for_unit("losos-login-bridge-manage.service")
      reports = ci_job(
          "1",
          {"uses": "losos/desktop-status", "with": {}, "name": "Status"},
          {"uses": "losos/desktop-lock", "with": {"user": "ada"}, "name": "Lock ada"},
      )
      assert reports[-1]["state"] == "success", reports
      log = "".join(r["log"] for r in reports)
      assert "Company account ada" in log, log
      assert "ada is locked" in log, log
      assert record("ada").get("locked") is True, record("ada")

      # A step outside the list: nothing of the job runs.
      reports = ci_job(
          "2",
          {"uses": "losos/desktop-unlock", "with": {"user": "ada"}},
          {"uses": "losos/desktop-shell", "with": {}},
      )
      assert reports[-1]["state"] == "error", reports
      assert record("ada").get("locked") is True, record("ada")

      # Nor does it touch an account that is not the company's.
      desktop.succeed(
          "NEWPASSWORD=Local-test-password-1 homectl create local --enforce-password-policy=no --no-ask-password"
      )
      reports = ci_job("3", {"uses": "losos/desktop-lock", "with": {"user": "local"}})
      assert reports[-1]["state"] == "failure", reports
      assert record("local").get("locked") is not True, record("local")

      reports = ci_job("4", {"uses": "losos/desktop-unlock", "with": {"user": "ada"}})
      assert reports[-1]["state"] == "success", reports
      assert record("ada").get("locked") is not True, record("ada")
''
