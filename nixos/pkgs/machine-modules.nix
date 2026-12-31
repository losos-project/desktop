# The kernel modules of a machine template (guest/common/kernel.nix): the
# kernel's, without the drivers for hardware that no template is given. They
# are most of the tree, and each is packed already, so they are as large in
# the image as they are here.
{
  lib,
  runCommand,
  kernel,
  kmod,
}:

runCommand "${kernel.name}-machine-modules" { } ''
  mkdir -p $out
  cp -r ${lib.getOutput "modules" kernel}/lib $out
  chmod -R u+w $out
  cd $out/lib/modules/*
  rm -rf build source
  cd kernel
  # A PC's cards, buses, sensors and disks.
  rm -rf drivers/{ata,bluetooth,comedi,firewire,gnss,greybus,hwmon,iio,infiniband,isdn,leds} \
    drivers/{media,mfd,mmc,most,mtd,nfc,nvme,pcmcia,platform,power,pwm,regulator,soundwire} \
    drivers/{spi,staging,thunderbolt,ufs,usb,video/fbdev} sound/{firewire,hda,isa,pci,soc,usb} \
    net/{bluetooth,can,ieee802154,mac80211,mac802154,nfc,wireless}
  find drivers/scsi drivers/input/touchscreen -mindepth 1 -maxdepth 1 -type d -exec rm -r {} +
  # Of the cards that draw, virtio's stays, and of the network ones virtio's
  # and those the kernel makes up itself, for a bridge or a VPN.
  find drivers/gpu/drm -mindepth 1 -maxdepth 1 -type d ! -name virtio -exec rm -r {} +
  rm -rf drivers/net/{arcnet,can,dsa,ethernet,fddi,fjes,hamradio,hippi,hyperv,ieee802154,mdio} \
    drivers/net/{pcs,phy,thunderbolt,usb,vmxnet3,wan,wireless,wwan,xen-netback}
  # The lists of what there is, anew.
  cd ..
  rm modules.{alias,dep,symbols}* modules.{devname,softdep}
  ${lib.getExe' kmod "depmod"} -b $out -a "$(basename "$PWD")"
''
