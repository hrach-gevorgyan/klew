/* NEAR-MISS — three levels, which is ordinary for an array transpose. Note
   the do/end pairs are balanced and the deepest point is what counts, not the
   total number of blocks. */
data work.shallow;
   set sdtm.vs;
   do i = 1 to 3;
      do j = 1 to 3;
         total = total + 1;
      end;
   end;
   do k = 1 to 3;
      do m = 1 to 3;
         other = other + 1;
      end;
   end;
run;
