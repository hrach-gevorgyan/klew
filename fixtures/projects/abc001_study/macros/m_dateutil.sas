/*---------------------------------------------------------------------------
  m_dateutil.sas — the bottom of the include chain. Character-date handling.

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

/* Converts an ISO 8601 character date to a SAS date, tolerating partial
   dates. Returns missing where the day or month is unknown. */
%macro dtc2dt(dtc=, out=);
   if length(&dtc) >= 10 then &out = input(substr(&dtc, 1, 10), yymmdd10.);
   else &out = .;
%mend dtc2dt;

/* Imputes the first day of the month for a partial date, per SAP 4.7. */
%macro dtc2dt_first(dtc=, out=);
   length __d $10;
   if length(&dtc) = 7 then __d = cats(&dtc, "-01");
   else if length(&dtc) = 4 then __d = cats(&dtc, "-01-01");
   else __d = &dtc;
   if length(__d) >= 10 then &out = input(substr(__d, 1, 10), yymmdd10.);
   else &out = .;
   drop __d;
%mend dtc2dt_first;

/* Imputes the last day of the month for a partial end date. */
%macro dtc2dt_last(dtc=, out=);
   length __d $10;
   if length(&dtc) = 7 then __d = cats(&dtc, "-", put(day(intnx("month",
      input(cats(&dtc, "-01"), yymmdd10.), 0, "end")), z2.));
   else if length(&dtc) = 4 then __d = cats(&dtc, "-12-31");
   else __d = &dtc;
   if length(__d) >= 10 then &out = input(substr(__d, 1, 10), yymmdd10.);
   else &out = .;
   drop __d;
%mend dtc2dt_last;

/* Study day, with no day zero — the convention every study argues about. */
%macro studyday(refdt=, dt=, out=);
   if nmiss(&refdt, &dt) = 0 then do;
      if &dt >= &refdt then &out = &dt - &refdt + 1;
      else &out = &dt - &refdt;
   end;
   else &out = .;
%mend studyday;

/* Duration in days between two dates, inclusive of both endpoints. */
%macro durdays(start=, end=, out=);
   if nmiss(&start, &end) = 0 then &out = &end - &start + 1;
   else &out = .;
%mend durdays;
