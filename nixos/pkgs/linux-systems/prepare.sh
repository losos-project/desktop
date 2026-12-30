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

# What apps need that an image for servers does not have: a terminal, fonts,
# OpenGL and Vulkan, and icons. Nothing that those only recommend, which would
# bring video codecs from one more server.
if command -v apt-get > /dev/null; then
  packages="dbus-user-session fontconfig fonts-dejavu-core fonts-noto-color-emoji fonts-ubuntu foot
    adwaita-icon-theme hicolor-icon-theme libegl1 libgl1 libgl1-mesa-dri mesa-vulkan-drivers xdg-utils"
else
  packages="adwaita-icon-theme default-fonts-core dnf5-plugin-automatic foot google-noto-color-emoji-fonts
    hicolor-icon-theme mesa-dri-drivers mesa-libEGL mesa-libGL mesa-vulkan-drivers xdg-utils"
fi
[ "$(cat /var/lib/losos/packages 2> /dev/null)" != "$packages" ] || exit 0

if command -v apt-get > /dev/null; then
  export DEBIAN_FRONTEND=noninteractive
  # A machine that was switched off half way has some to finish.
  dpkg --configure -a
  apt-get update
  # shellcheck disable=SC2086
  apt-get install --yes --no-install-recommends --option DPkg::Lock::Timeout=600 $packages
else
  # shellcheck disable=SC2086
  dnf install --assumeyes --setopt=install_weak_deps=False $packages
  # Ubuntu's image installs security updates by itself. So does this one now.
  printf '[commands]\napply_updates = yes\nupgrade_type = security\n' > /etc/dnf/automatic.conf
  systemctl enable --now dnf5-automatic.timer
fi
echo "$packages" > /var/lib/losos/packages

# It has done its part, and would look for the CD at every start.
touch /etc/cloud/cloud-init.disabled
