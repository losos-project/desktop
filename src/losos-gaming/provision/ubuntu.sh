#!/bin/bash
# What cloud-init runs, once, at the Linux gaming machine's first boot
# (docs/games-machine.md, "The Fortnite machine"). It turns Ubuntu's cloud
# image into a PC that meets Easy Anti-Cheat Linux v2's requirements and
# runs Epic's launcher on the card the machine was given, then powers the
# machine off: `losos-gaming ready` takes the installer screen away, and
# `losos-gaming start` boots the finished machine.
#
# A shell script, so it is one thing to read. The log is
# /var/log/losos-gaming-provision.log in the machine.
set -euo pipefail
exec > >(tee -a /var/log/losos-gaming-provision.log) 2>&1
export DEBIAN_FRONTEND=noninteractive

epic_deb='@EPIC_DEB@'
user=player

# The one account. Nobody types a password: the machine signs it in on its
# tty1 and draws the launcher on the card's screen. It can become root
# without one, which is what Epic's launcher needs to install its
# anti-cheat service, and why nothing but games lives in this machine.
id -u "$user" >/dev/null 2>&1 || useradd -m -s /bin/bash -G sudo,video,render,audio,input "$user"
passwd -l "$user"
echo "$user ALL=(ALL) NOPASSWD:ALL" >/etc/sudoers.d/90-losos-gaming
chmod 0440 /etc/sudoers.d/90-losos-gaming

# Multi-arch for Proton's 32-bit games, then the packages: the session
# (Sway, on the card's screen, with Xwayland for the launcher, which draws
# through X11), sound, the Vulkan and GL drivers for AMD and Intel cards in
# both widths, the keyring Epic's launcher keeps its sign-in in, and the
# launcher's own libraries. linux-image-generic is the signed kernel with
# the drivers a graphics card needs; the cloud image's own
# linux-image-virtual already pulls in the same kernel without them.
dpkg --add-architecture i386
apt-get update
apt-get install -y \
  linux-image-generic linux-firmware \
  sway foot xwayland dbus-user-session \
  pipewire pipewire-pulse wireplumber \
  mesa-vulkan-drivers mesa-vulkan-drivers:i386 libvulkan1 libvulkan1:i386 \
  libgl1-mesa-dri libgl1-mesa-dri:i386 libgl1:i386 \
  libasound2t64:i386 libpulse0:i386 libfreetype6:i386 \
  gnome-keyring libsecret-tools \
  libwebkit2gtk-4.1-0 libgtk-3-0t64 \
  ubuntu-drivers-common pciutils mokutil curl ca-certificates qemu-guest-agent polkitd

# Everything the player's session asks root for is answered yes: Epic's
# launcher installs its anti-cheat service through polkit the first time
# Fortnite starts, and nothing is there to answer a prompt.
install -d /etc/polkit-1/rules.d
cat >/etc/polkit-1/rules.d/90-losos-gaming.rules <<'RULE'
polkit.addRule(function (action, subject) {
  if (subject.user == "player") {
    return polkit.Result.YES;
  }
});
RULE

# NVIDIA: Canonical's own signed modules, which Easy Anti-Cheat accepts
# (the kernel loads only modules signed with a well-known key under
# lockdown). ubuntu-drivers installs linux-modules-nvidia-*-generic, not
# a DKMS build signed with a key made on this machine.
if lspci -nn | grep -qi '\[10de:'; then
  ubuntu-drivers install
fi

# Epic's launcher, from Epic. Its licence lets nobody pass it on, so this
# is downloaded here, from Epic, and never shipped with the OS.
curl --fail --silent --show-error --location --proto '=https' --tlsv1.2 \
  --output /tmp/epic-games-launcher.deb "$epic_deb"
apt-get install -y /tmp/epic-games-launcher.deb
rm -f /tmp/epic-games-launcher.deb

# Easy Anti-Cheat Linux v2's boot requirements that the cloud image does
# not meet by itself: lockdown in integrity mode, the IOMMU on with
# passthrough off (the machine has an emulated Intel IOMMU for it), kexec
# off, and the BPF security module loaded, appended to the ones the kernel
# already has. Secure Boot with Canonical's keys, the signed kernel and
# the TPM's measured boot come from Ubuntu's own shim and GRUB under the
# machine's firmware. /etc/default/grub.d is where Ubuntu reads a
# drop-in; the player's checks run at game start, so these only need to
# be in the entry the machine boots.
lsm=$(cat /sys/kernel/security/lsm)
case ",$lsm," in *,bpf,*) ;; *) lsm="$lsm,bpf" ;; esac
cat >/etc/default/grub.d/90-eac.cfg <<GRUB
GRUB_CMDLINE_LINUX_DEFAULT="\$GRUB_CMDLINE_LINUX_DEFAULT lockdown=integrity intel_iommu=on iommu.passthrough=0 sysctl.kernel.kexec_load_disabled=1 lsm=$lsm"
GRUB
update-grub

# Sign in on tty1 without a password and start the session there.
mkdir -p /etc/systemd/system/getty@tty1.service.d
cat >/etc/systemd/system/getty@tty1.service.d/autologin.conf <<'GETTY'
[Service]
ExecStart=
ExecStart=-/sbin/agetty --autologin player --noclear %I $TERM
GETTY
install -d -o "$user" -g "$user" "/home/$user/.config/sway"
cat >"/home/$user/.profile" <<'PROFILE'
if [ -z "${WAYLAND_DISPLAY-}" ] && [ "$(tty)" = /dev/tty1 ]; then
  exec dbus-run-session -- sway
fi
PROFILE
# The keyring first, with an empty password and nothing to prompt for,
# since nobody signs in by hand; then the launcher, which asks for Epic's
# own sign-in. Sway has nothing else on screen.
cat >"/home/$user/.config/sway/config" <<'SWAY'
default_border none
exec sh -c 'printf "" | gnome-keyring-daemon --daemonize --login --components=secrets >/dev/null; exec EpicGamesLauncher'
SWAY
chown -R "$user:$user" "/home/$user"

systemctl enable qemu-guest-agent.service || true
echo "losos-gaming: provisioned; powering off"
poweroff
