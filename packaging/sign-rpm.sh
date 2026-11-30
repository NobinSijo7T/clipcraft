#!/usr/bin/env bash
set -euo pipefail

if [ "$#" -lt 1 ]; then
    echo "Usage: $0 RPM_FILE..." >&2
    exit 2
fi

: "${PACKAGE_SIGNING_KEY_ID:?PACKAGE_SIGNING_KEY_ID must contain the full signing-key fingerprint}"
: "${GNUPGHOME:?GNUPGHOME must point to the temporary signing keyring}"
: "${GPG_PASSPHRASE_FILE:?GPG_PASSPHRASE_FILE must point to the protected passphrase file}"

RPM_MACROS="$(rpm --showrc)"
RPM_SIGN_MACRO="$(printf '%s\n' "${RPM_MACROS}" | sed -n '/__gpg_sign_cmd/,+6p')"
if [ -z "${RPM_SIGN_MACRO}" ]; then
    echo "ERROR: the installed RPM package does not expose __gpg_sign_cmd" >&2
    exit 1
fi

printf 'RPM signing runtime: %s\n' "$(rpm --version)"
printf 'Installed RPM signing macro:\n%s\n' "${RPM_SIGN_MACRO}"

RPM_SIGN_ARGS=(
    --define "_gpg_name ${PACKAGE_SIGNING_KEY_ID}"
    --define "_openpgp_sign_id ${PACKAGE_SIGNING_KEY_ID}"
    --define "_gpg_path ${GNUPGHOME}"
    --define "_gpg_passphrase_file ${GPG_PASSPHRASE_FILE}"
)

if [[ "${RPM_MACROS}" == *'%{?_gpg_sign_cmd_extra_args}'* ]]; then
    echo "RPM signing uses _gpg_sign_cmd_extra_args."
    RPM_SIGN_ARGS+=(
        --define
        '_gpg_sign_cmd_extra_args --batch --pinentry-mode loopback --passphrase-file %{shescape:%{_gpg_passphrase_file}}'
    )
else
    echo "RPM lacks _gpg_sign_cmd_extra_args; using the compatible __gpg_sign_cmd override."
    if [[ "${RPM_SIGN_MACRO}" == *'%{?_openpgp_sign_id'* ]]; then
        RPM_SIGN_ARGS+=(
            --define
            '__gpg_sign_cmd %{shescape:%{__gpg}} --no-verbose --no-armor --no-secmem-warning %{?_gpg_path:--homedir %{shescape:%{_gpg_path}}} %{?_gpg_digest_algo:--digest-algo=%{_gpg_digest_algo}} --batch --pinentry-mode loopback --passphrase-file %{shescape:%{_gpg_passphrase_file}} %{?_openpgp_sign_id:-u %{shescape:%{_openpgp_sign_id}}} -sbo %{shescape:%{2}} -- %{shescape:%{1}}'
        )
    else
        RPM_SIGN_ARGS+=(
            --define
            '__gpg_sign_cmd %{shescape:%{__gpg}} gpg --no-verbose --no-armor --no-secmem-warning %{?_gpg_path:--homedir %{shescape:%{_gpg_path}}} %{?_gpg_digest_algo:--digest-algo=%{_gpg_digest_algo}} --batch --pinentry-mode loopback --passphrase-file %{shescape:%{_gpg_passphrase_file}} %{?_gpg_name:-u %{shescape:%{_gpg_name}}} -sbo %{shescape:%{?__signature_filename}} %{?__plaintext_filename:-- %{shescape:%{__plaintext_filename}}}'
        )
    fi
fi

for rpm_file in "$@"; do
    if [ ! -s "${rpm_file}" ]; then
        echo "ERROR: RPM file is missing or empty: ${rpm_file}" >&2
        exit 1
    fi
    rpmsign --addsign "${RPM_SIGN_ARGS[@]}" "${rpm_file}"
done
