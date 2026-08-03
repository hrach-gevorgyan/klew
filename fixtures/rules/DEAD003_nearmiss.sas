/* NEAR-MISS — three uses that are easy to miss: in a dataset name, inside a
   double-quoted string where SAS resolves macro variables, and in an
   expression. None of them look like a reference at a glance. */
%let lib = work;
%let studyid = ABC-001;
%let threshold = 65;

data &lib..x;
   set sdtm.dm;
   study = "Study &studyid";
   if age > &threshold then agegr = "OLD";
run;
