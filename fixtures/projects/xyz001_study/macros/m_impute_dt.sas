/*----------------------------------------------------------------------------
  Macro    : %impute_dt
  Purpose  : Turn a partial ISO 8601 --DTC into a numeric date with an imputation flag.
  Params   : dtc=   the character ISO 8601 date, may be partial
             dt=    numeric date to create
             dtf=   imputation flag to create: Y month and day, M day, blank none
             to=    START imputes to the first of the period, END to the last
  Example  : %impute_dt(dtc=AESTDTC, dt=ASTDT, dtf=ASTDTF, to=START);
  ----------------------------------------------------------------------------
  A missing day is not a missing date. Dropping the record loses the event;
  imputing it silently makes a study day that nobody can reproduce. The flag is
  the whole point: ADaM requires the reader to be able to tell which dates were
  derived, and a table of treatment-emergent events built on unflagged
  imputation cannot be checked at all.
  ----------------------------------------------------------------------------*/
%macro impute_dt(dtc=, dt=, dtf=, to=START);

   length &dtf $1;
   &dt  = .;
   &dtf = "";

   if not missing(&dtc) then do;
      if length(&dtc) >= 10 then do;
         &dt = input(substr(&dtc, 1, 10), ?? is8601da.);
      end;
      else if length(&dtc) = 7 then do;
         /* YYYY-MM: the day is unknown. */
         %if %upcase(&to) = START %then %do;
            &dt = input(cats(&dtc, "-01"), ?? is8601da.);
         %end;
         %else %do;
            &dt = intnx("month", input(cats(&dtc, "-01"), ?? is8601da.), 0, "end");
         %end;
         &dtf = "D";
      end;
      else if length(&dtc) = 4 then do;
         /* YYYY: month and day both unknown. */
         %if %upcase(&to) = START %then %do;
            &dt = input(cats(&dtc, "-01-01"), ?? is8601da.);
         %end;
         %else %do;
            &dt = input(cats(&dtc, "-12-31"), ?? is8601da.);
         %end;
         &dtf = "M";
      end;
   end;

   format &dt is8601da.;

%mend impute_dt;
