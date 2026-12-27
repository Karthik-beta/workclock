- Python: every method that takes a datetime failed with an `AttributeError` on
  [pendulum](https://pendulum.eustace.io) datetimes, and so did a pendulum
  duration as an amount. Both now work.
