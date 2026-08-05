/*----------------------------------------------------------------------------
  Legacy helpers from the version 1.0 analysis, kept while the interim was
  still being questioned. The final analysis uses the BDS macros instead.
  ----------------------------------------------------------------------------*/

%macro v1_agegroup(age=, out=);
   if &age < 65 then &out = 1;
   else if &age < 75 then &out = 2;
   else &out = 3;
%mend v1_agegroup;

%macro v1_bmi(wt=, ht=, out=);
   if not missing(&wt) and not missing(&ht) and &ht > 0
      then &out = &wt / ((&ht / 100) ** 2);
%mend v1_bmi;

%macro v1_sevmap(sev=, out=);
   select (upcase(&sev));
      when ("MILD")     &out = 1;
      when ("MODERATE") &out = 2;
      when ("SEVERE")   &out = 3;
      otherwise         &out = .;
   end;
%mend v1_sevmap;

%macro v1_pctfmt(n=, d=, out=);
   if &d > 0 then &out = put(100 * &n / &d, 5.1);
   else &out = "";
%mend v1_pctfmt;

%macro v1_transfer(data=, to=);
   proc copy in = &data out = &to memtype = data;
   run;
%mend v1_transfer;
