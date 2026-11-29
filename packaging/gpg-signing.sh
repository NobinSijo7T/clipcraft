#!/usr/bin/env bash

gpg_sign() {
    gpg --homedir "${GNUPGHOME:?GNUPGHOME must point to the temporary signing keyring}" \
        --batch \
        --yes \
        --pinentry-mode loopback \
        --passphrase-file "${GPG_PASSPHRASE_FILE:?GPG_PASSPHRASE_FILE must point to the protected passphrase file}" \
        "$@"
}
