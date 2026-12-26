/// On leaving a site, resolve the operation for each departed portion once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Departure {
    ExpireDisables,
    TransferWard,
}
