FROM alpine:3.20

RUN apk add --no-cache openssh-server netcat-openbsd \
    && ssh-keygen -A \
    && adduser -D -s /bin/sh qf_ssh \
    && echo "qf_ssh:qf_ssh_pass" | chpasswd \
    && mkdir -p /home/qf_ssh/.ssh \
    && chmod 700 /home/qf_ssh/.ssh \
    && chown -R qf_ssh:qf_ssh /home/qf_ssh/.ssh

COPY sshd_config /etc/ssh/sshd_config

COPY entrypoint.sh /entrypoint.sh
RUN chmod +x /entrypoint.sh

EXPOSE 22
ENTRYPOINT ["/entrypoint.sh"]
