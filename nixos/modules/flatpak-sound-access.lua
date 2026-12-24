-- What a client with restricted access finds in PipeWire: the speakers and
-- microphones, and of everything else only what is its own. App machines'
-- sound server (flatpak-sound.conf) gives each of its clients that access.
-- Without it a client reads every other's name, process and streams, and can
-- record those streams.

local manager = PermissionManager ()
manager:set_default_permissions (Perm.NONE)
-- To make streams with.
manager:set_core_permissions (Perm.RX)

for _, interest in ipairs {
  Interest { type = "factory" },
  Interest { type = "link" },
  Interest { type = "device", Constraint { "media.class", "=", "Audio/Device" } },
  Interest { type = "metadata", Constraint { "metadata.name", "=", "default" } },
  Interest { type = "node", Constraint { "media.class", "matches", "Audio/*" } },
} do
  manager:add_interest_match_simple (Perm.RX, interest)
end

manager:add_interest_match (
  function (_, client, object)
    return object ["bound-id"] == client ["bound-id"] and Perm.ALL or Perm.NONE
  end,
  Interest { type = "client" }
)

manager:add_interest_match (
  function (_, client, node)
    local owner = tonumber (node:get_property ("client.id"))
    return owner == client ["bound-id"] and Perm.ALL or Perm.NONE
  end,
  Interest { type = "node", Constraint { "media.class", "matches", "Stream/*" } }
)

SimpleEventHook {
  name = "client/flatpak-sound-access",
  before = "client/find-default-access",
  after = "client/find-config-access",
  interests = {
    EventInterest { Constraint { "event.type", "=", "select-access" } },
  },
  execute = function (event)
    local client = event:get_subject ()
    if client:get_property ("pipewire.client.access") == "restricted" then
      -- The manager may not know of it yet, and a program of PulseAudio's
      -- that does not find itself does not connect.
      client:update_permissions { [client ["bound-id"]] = "all" }
      event:set_data ("permission-manager", manager)
    end
  end
}:register ()

-- Now rather than at the first client, which would wait for it.
manager:activate (Features.ALL, function (_, problem)
  if problem then
    Log.warning ("no permissions for restricted clients: " .. tostring (problem))
  end
end)
