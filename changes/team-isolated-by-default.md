Changed
In a git repository every team task that names files works on its own branch without the lead asking for it, so parallel tasks no longer write straight into your checkout. A lead that wants a task in your folder sets `isolated: false` with a reason (`in_place`), and such tasks run one at a time.
