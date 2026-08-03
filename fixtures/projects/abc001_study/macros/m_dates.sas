/*---------------------------------------------------------------------------
  m_dates.sas — date derivations. Level 3 of the include chain.

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%include "macros/m_dateutil.sas";

/* Treatment-emergent window: first dose to last dose + the follow-up period
   defined in SAP 4.9. */
%macro te_window(trtsdt=, trtedt=, followup=30, startvar=__tewin1, endvar=__tewin2);
   &startvar = &trtsdt;
   if not missing(&trtedt) then &endvar = &trtedt + &followup;
   else &endvar = .;
%mend te_window;

/* Analysis visit windowing against the target day, per the visit windows in
   SAP appendix 2. */
%macro visit_window(ady=, targets=, windows=, avisitn=, avisit=);
   length &avisit $40;
   &avisitn = .;
   &avisit  = "";
   %local i target lower upper;
   %let i = 1;
   %do %while (%scan(&targets, &i, %str( )) ne );
      %let target = %scan(&targets, &i, %str( ));
      %let lower  = %scan(&windows, %eval(&i * 2 - 1), %str( ));
      %let upper  = %scan(&windows, %eval(&i * 2), %str( ));
      if &ady >= &lower and &ady <= &upper then do;
         &avisitn = &target;
         &avisit  = cats("Day ", put(&target, best.));
      end;
      %let i = %eval(&i + 1);
   %end;
%mend visit_window;

/* Age at reference date, in whole years. */
%macro age_at(brthdt=, refdt=, out=);
   if nmiss(&brthdt, &refdt) = 0 then
      &out = floor((intck("month", &brthdt, &refdt) -
             (day(&refdt) < day(&brthdt))) / 12);
   else &out = .;
%mend age_at;

/* Age group per protocol section 6.1. */
%macro agegroup(age=, grpn=, grp=);
   length &grp $16;
   if      . < &age <  65 then do; &grpn = 1; &grp = "<65 years";    end;
   else if 65 <= &age < 75 then do; &grpn = 2; &grp = "65-74 years"; end;
   else if &age >= 75      then do; &grpn = 3; &grp = ">=75 years";  end;
   else                         do; &grpn = .; &grp = "";            end;
%mend agegroup;
