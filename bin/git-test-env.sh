# Source before creating temporary Git repositories. A hook can export
# paths into the caller's checkout even after we change directories.
git_local_vars="$(git rev-parse --local-env-vars)"
for git_var in $git_local_vars; do
	unset "$git_var"
done
unset git_var git_local_vars

# The fixtures install their own hooks and push only to local mirrors.
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null
export GIT_TEMPLATE_DIR="" GIT_ALLOW_PROTOCOL=file
unset CI_PRE_PUSH_MODE CI_PRE_PUSH_NO_CACHE CI_PRE_PUSH_DRY_RUN CI_PRE_PUSH_STAMP_TTL
