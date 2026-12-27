- Python: calling `RecurringHoliday(...)` raises `TypeError`. Its arguments were
  private and unchecked; use a class method, such as
  `RecurringHoliday.fixed(12, 25)`.
