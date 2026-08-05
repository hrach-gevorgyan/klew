/*----------------------------------------------------------------------------
  Macro    : %visit_window
  Purpose  : Assign AVISIT and AVISITN from study day, using the windows in
             SAP section 5.3.
  Params   : ady=      the study-day variable already on the record
             targets=  space-delimited target days, in protocol order
             windows=  lower and upper bound per target, in the same order
             avisitn=  numeric analysis visit to create
             avisit=   character analysis visit label to create
  Example  : %visit_window(ady=ADY, targets=1 14 28 56 84 168 252 364,
                           windows=-6 7 8 21 22 42 43 70 71 126 127 210
                                   211 308 309 420,
                           avisitn=AVISITN, avisit=AVISIT);
  ----------------------------------------------------------------------------
  Used by every BDS dataset, which is what makes it the single most
  load-bearing macro in the study: a window that moves by one day moves every
  by-visit table at once, and nothing in the output points back here.

  Unscheduled assessments keep their own label rather than being forced into
  the nearest window, which would corrupt the by-visit means.
  ----------------------------------------------------------------------------*/
%macro visit_window(ady=, targets=, windows=, avisitn=, avisit=);

   %local i n target lower upper;
   %let n = %sysfunc(countw(&targets));

   if missing(&ady) then do;
      &avisitn = .;
      &avisit  = "";
   end;

   %do i = 1 %to &n;
      %let target = %scan(&targets, &i);
      %let lower  = %scan(&windows, %eval(&i * 2 - 1));
      %let upper  = %scan(&windows, %eval(&i * 2));

      else if &lower <= &ady <= &upper then do;
         &avisitn = &target;
         &avisit  = put(&target, avisitnf.);
      end;
   %end;

   else do;
      &avisitn = .;
      &avisit  = "Unscheduled";
   end;

%mend visit_window;
