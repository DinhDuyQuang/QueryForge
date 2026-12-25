#!/bin/sh
set -e

if [ -f /etc/qf-ssh/authorized_keys ]; then
    cp /etc/qf-ssh/authorized_keys /home/qf_ssh/.ssh/authorized_keys
    chown qf_ssh:qf_ssh /home/qf_ssh/.ssh/authorized_keys
    chmod 600 /home/qf_ssh/.ssh/authorized_keys
fi

exec /usr/sbin/sshd -D -e
