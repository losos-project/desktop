# What a machine does as root before its app server starts, every time
# (cloud-config.yaml). Ubuntu's sh and Fedora's both run it.
set -eu

# This PC's time zone, which QEMU hands over.
modprobe qemu_fw_cfg 2> /dev/null || true
zone=$(cat /sys/firmware/qemu_fw_cfg/by_name/opt/losos/timezone/raw 2> /dev/null || true)
if [ -n "$zone" ] && [ -e "/usr/share/zoneinfo/$zone" ]; then
  timedatectl set-timezone "$zone" || true
fi

mkdir -p /usr/local/share/applications /var/lib/losos
cp /run/losos/applications/* /usr/local/share/applications/

# GNOME's apps bring the desktop portal, whose helpers draw on a display of the
# whole session. Only apps have one here, so the portal would wait 25 seconds
# for a helper that ended at once, several times over, and the app with it.
if [ ! -e /etc/xdg-desktop-portal/portals.conf ]; then
  mkdir -p /etc/xdg-desktop-portal
  printf '[preferred]\ndefault=none\n' > /etc/xdg-desktop-portal/portals.conf
fi

# What apps need that an image for servers does not have: a terminal, fonts,
# OpenGL and Vulkan, and icons. Nothing that those only recommend, which would
# bring video codecs from one more server.
if command -v apt-get > /dev/null; then
  packages="dbus-user-session fontconfig fonts-dejavu-core fonts-noto-color-emoji fonts-ubuntu foot
    adwaita-icon-theme hicolor-icon-theme libegl1 libgl1 libgl1-mesa-dri mesa-vulkan-drivers
    openssh-client polkitd xdg-utils"
else
  packages="adwaita-icon-theme default-fonts-core dnf5-plugin-automatic foot google-noto-color-emoji-fonts
    hicolor-icon-theme mesa-dri-drivers mesa-libEGL mesa-libGL mesa-vulkan-drivers xdg-utils"
fi
[ "$(cat /var/lib/losos/packages 2> /dev/null)" != "$packages" ] || exit 0

# What nobody uses here (docs/linux-apps.md#a-slim-system). Only a new machine
# loses it: in an older one the person may have come to need it.
unused=
if [ ! -e /var/lib/losos/packages ]; then
  if command -v apt-get > /dev/null; then
    unused="amd64-microcode apport intel-microcode lxd-agent-loader lxd-installer openssh-server
      python3-apport snapd ssh-import-id ubuntu-pro-client"
  else
    unused="console-login-helper-messages openssh-server podman qemu-guest-agent sssd-client"
  fi
fi

if command -v apt-get > /dev/null; then
  export DEBIAN_FRONTEND=noninteractive
  # A machine that was switched off half way has some to finish.
  dpkg --configure -a
  # The small image leaves out every app's languages but English.
  sed -i '\|/usr/share/locale/|d' /etc/dpkg/dpkg.cfg.d/excludes 2> /dev/null || true
  apt-get update
  # shellcheck disable=SC2086
  apt-get install --yes --no-install-recommends --option DPkg::Lock::Timeout=600 $packages
  # shellcheck disable=SC2086
  [ -z "$unused" ] || apt-get purge --yes --auto-remove --option DPkg::Lock::Timeout=600 $unused
  # For a PC's own hardware, and news from Ubuntu. unattended-upgrades stays:
  # it is what lets an update finish before the system stops.
  [ -z "$unused" ] || for unit in gpu-manager.service ubuntu-drivers.service \
    secureboot-db.service motd-news.timer; do
    systemctl disable --now "$unit" 2> /dev/null || true
  done
  apt-get clean
else
  # shellcheck disable=SC2086
  dnf install --assumeyes --setopt=install_weak_deps=False $packages
  # shellcheck disable=SC2086
  [ -z "$unused" ] || dnf remove --assumeyes $unused
  dnf clean packages
  # Ubuntu's image installs security updates by itself. So does this one now.
  printf '[commands]\napply_updates = yes\nupgrade_type = security\n' > /etc/dnf/automatic.conf
  systemctl enable --now dnf5-automatic.timer
  # Nobody signs in on a screen here, or has a home folder that
  # systemd-homed looks after.
  [ -z "$unused" ] || systemctl disable --now kmsconvt@tty1.service kmsconvt@.service \
    systemd-homed.service systemd-homed-activate.service 2> /dev/null || true
fi
echo "$packages" > /var/lib/losos/packages

# It has done its part, and would look for the CD at every start.
touch /etc/cloud/cloud-init.disabled
