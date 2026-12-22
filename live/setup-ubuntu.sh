#!/bin/sh
# Ubuntu exactly as Canonical ships it, signed straight in. Runs inside the new
# layer, as root.
set -eu
# Ubuntu expects to find an install disc. There isn't one here.
grep -rl 'file:/*cdrom' /etc/apt | xargs -r rm
useradd -m -u 1000 -s /bin/bash -c Ubuntu -G sudo,audio,video,plugdev,netdev,adm ubuntu
passwd -d ubuntu > /dev/null
echo "ubuntu ALL=(ALL) NOPASSWD: ALL" > /etc/sudoers.d/ubuntu
chmod 440 /etc/sudoers.d/ubuntu
sed -i -e 's/^#* *AutomaticLoginEnable *=.*/AutomaticLoginEnable=true/' -e 's/^#* *AutomaticLogin *=.*/AutomaticLogin=ubuntu/' /etc/gdm3/custom.conf
grep -q '^AutomaticLogin=ubuntu' /etc/gdm3/custom.conf
# The questions Ubuntu asks a brand new user.
install -d -o ubuntu -g ubuntu /home/ubuntu/.config
echo yes > /home/ubuntu/.config/gnome-initial-setup-done
chown ubuntu:ubuntu /home/ubuntu/.config/gnome-initial-setup-done
mkdir -p /etc/cloud
touch /etc/cloud/cloud-init.disabled
# These tell Ubuntu its caches are current, or it rebuilds them at every start.
ldconfig
systemd-hwdb update
journalctl --update-catalog
touch /etc/.updated /var/.updated
rm -rf /tmp/*
