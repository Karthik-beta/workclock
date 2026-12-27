- JavaScript: **breaking.** `new Schedule` and `new HolidayRules` throw a
  `TypeError` for a field they do not take, in the options, a rule or a
  holiday. A misspelt `timezone` was ignored before and gave a schedule in
  UTC. Correct the name or remove the field; one that is `undefined` still
  counts as absent.
